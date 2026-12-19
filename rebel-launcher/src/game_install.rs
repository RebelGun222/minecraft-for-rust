use anyhow::{Context,Result,ensure};
use rebel_launcher::Release;
#[cfg(test)]
use rebel_launcher::WINDOWS_X64_ASSET;
use sha2::{Digest,Sha256};
use std::{collections::BTreeSet,fs::{self,File,OpenOptions},io::{self,Read,Seek,Write},path::{Path,PathBuf}};
use zip::ZipArchive;

const MAX_ZIP:u64=1024*1024*1024;
const MAX_EXPANDED:u64=2*MAX_ZIP;
const ROOT:&str="AtomicGame263/";

fn regular_dir(p:&Path)->bool {
    let Ok(m)=fs::symlink_metadata(p) else{return false};
    #[cfg(windows)]
    {use std::os::windows::fs::MetadataExt; m.is_dir()&&m.file_attributes()&0x400==0}
    #[cfg(not(windows))]
    {m.is_dir()&&!m.file_type().is_symlink()}
}
fn child_dir(parent:&Path,name:&str)->Result<PathBuf>{
    ensure!(regular_dir(parent),"Ожидалась обычная папка");
    let p=parent.join(name);
    match fs::create_dir(&p){
        Ok(())=>(),
        Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>(),
        Err(e)=>return Err(e.into())
    }
    ensure!(regular_dir(&p),"Папка Atomic не должна быть ссылкой");
    Ok(p)
}
fn permitted(name:&str)->bool{
    matches!(name,"horizon-client.exe"|"horizon-prepare.exe"|"research-lock.json"|
        "LICENSE"|"THIRD_PARTY_NOTICES.md"|"launch-guide.md"|"LICENSES/MIT.txt"|
        "LICENSES/GPL-3.0.txt"|"BUILD-STATUS.txt"|"horizon-wasm-std.wasm")
}
fn pe_x64(path:&Path)->Result<()> {
    let mut file=File::open(path)?;
    let mut b=[0;64];
    file.read_exact(&mut b)?;
    ensure!(&b[..2]==b"MZ","Некорректный EXE");
    use std::io::SeekFrom;
    let at=u32::from_le_bytes(b[60..64].try_into().unwrap());
    ensure!((64..=4096).contains(&at),"Некорректный PE-заголовок");
    file.seek(SeekFrom::Start(at.into()))?;
    let mut pe=[0;26];
    file.read_exact(&mut pe)?;
    ensure!(&pe[..4]==b"PE\0\0"&&pe[4..6]==[0x64,0x86]&&pe[24..26]==[0x0b,0x02],"Ожидался EXE Windows x64");
    Ok(())
}
fn unpack<R:Read+Seek>(stream:R,out:&Path)->Result<()> {
    let mut archive=ZipArchive::new(stream)?;
    ensure!((4..=24).contains(&archive.len()),"Неожиданный состав ZIP");
    let mut names=BTreeSet::new();
    let mut expanded=0u64;
    for i in 0..archive.len(){
        let mut z=archive.by_index(i)?;
        let unix_type=z.unix_mode().unwrap_or(0)&0o170000;
        if z.is_dir(){
            ensure!(matches!(z.name(),"AtomicGame263/"|"AtomicGame263/LICENSES/")&&matches!(unix_type,0|0o040000),"Посторонняя папка в ZIP");
            continue
        }
        ensure!(matches!(unix_type,0|0o100000),"Ссылки и специальные файлы не допускаются");
        let name=z.name().strip_prefix(ROOT).context("Неожиданный корень ZIP")?.to_owned();
        ensure!(permitted(&name)&&names.insert(name.clone()),"Лишний или повторяющийся файл в ZIP");
        let bytes=z.size();
        expanded=expanded.checked_add(bytes).context("Слишком большой ZIP")?;
        ensure!(expanded<=MAX_EXPANDED&&bytes<=MAX_ZIP,"Превышен размер распаковки");
        let target=out.join(&name);
        if name.starts_with("LICENSES/"){child_dir(out,"LICENSES")?;}
        let mut dest=OpenOptions::new().create_new(true).write(true).open(target)?;
        ensure!(io::copy(&mut z.by_ref().take(bytes+1),&mut dest)?==bytes,"Размер файла в ZIP не совпал");
        dest.sync_all()?;
    }
    for required in ["horizon-client.exe","horizon-prepare.exe","research-lock.json","LICENSE"] {
        ensure!(names.contains(required),"Не хватает обязательного файла: {required}");
    }
    pe_x64(&out.join("horizon-client.exe"))?;
    pe_x64(&out.join("horizon-prepare.exe"))?;
    let lock=File::open(out.join("research-lock.json"))?;
    ensure!(lock.metadata()?.len()<=1024*1024,"Некорректный research-lock");
    let doc:serde_json::Value=serde_json::from_reader(lock)?;
    ensure!(doc["minecraft"]["version"].as_str()==Some("26.3"),"Архив не для версии 26.3");
    Ok(())
}
fn version_name(release:&Release)->Result<String>{
    ensure!(release.build>0&&release.sha256.len()==64&&release.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')),"Некорректное имя игрового релиза");
    Ok(format!("26.3-{}{}-{}",if release.preview{"test-"}else{""},release.build,&release.sha256[..12]))
}
fn existing_in(versions:&Path,release:&Release)->Result<Option<PathBuf>>{
    if !regular_dir(versions){return Ok(None);}
    let path=versions.join(version_name(release)?);
    if !regular_dir(&path){return Ok(None);}
    for binary in ["horizon-client.exe","horizon-prepare.exe"]{
        let e=path.join(binary);
        if !fs::symlink_metadata(&e).is_ok_and(|m|m.is_file()&&!m.file_type().is_symlink())||pe_x64(&e).is_err(){return Ok(None);}
    }
    let Ok(f)=File::open(path.join("research-lock.json")) else{return Ok(None)};
    let Ok(doc)=serde_json::from_reader::<_,serde_json::Value>(f.take(1024*1024+1))else{return Ok(None)};
    if doc["minecraft"]["version"].as_str()!=Some("26.3"){return Ok(None);}
    Ok(Some(path))
}
#[cfg(windows)]
pub fn locate_existing(release:&Release)->Option<PathBuf>{
    let p=std::env::var_os("APPDATA").map(PathBuf::from).filter(|p|p.is_absolute())?;
    let minecraft=p.join(".minecraft"); let atomic=minecraft.join("atomic");
    if !regular_dir(&p)||!regular_dir(&minecraft)||!regular_dir(&atomic){return None;}
    existing_in(&atomic.join("versions"),release).ok().flatten()
}
fn install_verified<R:Read>(release:&Release,input:R,versions:&Path)->Result<PathBuf>{
    let expected=release.canonical_download_url();
    ensure!(release.url==expected&&release.build>0&&(1..=MAX_ZIP).contains(&release.bytes),"Неизвестный релиз игры");
    ensure!(release.sha256.len()==64&&release.sha256.bytes().all(|b|b.is_ascii_digit()||matches!(b,b'a'..=b'f')),"Некорректный SHA-256");
    ensure!(regular_dir(versions),"Некорректная папка установки");
    let name=version_name(release)?;
    let final_path=versions.join(name);
    ensure!(!final_path.try_exists()?,"Эта сборка уже установлена, файлы не изменены");
    let stage=tempfile::Builder::new().prefix(".incoming-").tempdir_in(versions)?;
    let mut zip_file=File::options().create_new(true).read(true).write(true).open(stage.path().join("package.zip"))?;
    let mut reader=input.take(release.bytes+1);
    let mut hash=Sha256::new();let mut seen=0u64;let mut buf=[0;65536];
    loop {
        let n=reader.read(&mut buf)?;if n==0{break}
        seen+=n as u64;
        ensure!(seen<=release.bytes,"Скачано больше ожидаемого");
        hash.update(&buf[..n]);zip_file.write_all(&buf[..n])?;
    }
    ensure!(seen==release.bytes&&format!("{:x}",hash.finalize())==release.sha256,"Размер или SHA-256 не совпали");
    zip_file.sync_all()?;zip_file.rewind()?;
    let payload=child_dir(stage.path(),"verified")?;
    unpack(zip_file,&payload)?;
    ensure!(!final_path.try_exists()?,"Эту сборку уже установил другой процесс");
    fs::rename(&payload,&final_path)?;
    Ok(final_path)
}

#[cfg(windows)]
pub fn download(release:Release)->Result<PathBuf>{
    let root=PathBuf::from(std::env::var_os("APPDATA").context("Не найдена папка AppData")?);
    ensure!(root.is_absolute(),"Не найден корректный AppData");
    let expected=release.canonical_download_url();
    ensure!(release.url==expected&&release.build>0&&(1..=MAX_ZIP).contains(&release.bytes),"Неизвестный релиз игры");
    let agent=ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(180)).redirects(0).build();
    let mut url=expected;let mut response=None;
    for _ in 0..4{
        let r=agent.get(&url).set("User-Agent","Atomic-Launcher/0.5").call().map_err(|_|anyhow::anyhow!("Не удалось скачать архив GitHub"))?;
        match r.status(){
            200=>{response=Some(r);break;}
            301|302|303|307|308=>{
                let next=r.header("Location").context("Некорректный ответ GitHub")?;
                ensure!(next.starts_with("https://release-assets.githubusercontent.com/")||next.starts_with("https://objects.githubusercontent.com/"),"Неожиданный адрес архива");
                url=next.to_owned();
            }
            _=>anyhow::bail!("GitHub не выдал архив игры"),
        }
    }
    let response=response.context("Не удалось получить архив")?;
    let minecraft=child_dir(&root,".minecraft")?;
    let atomic=child_dir(&minecraft,"atomic")?;
    let versions=child_dir(&atomic,"versions")?;
    install_verified(&release,response.into_reader(),&versions)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;
    use zip::{ZipWriter,write::SimpleFileOptions};
    fn pe()->Vec<u8>{let mut b=vec![0;2048];b[..2].copy_from_slice(b"MZ");b[60]=0x80;b[128..132].copy_from_slice(b"PE\0\0");b[132..134].copy_from_slice(&[0x64,0x86]);b[152..154].copy_from_slice(&[0xb,2]);b}
    fn zip(extra:Option<&str>)->Vec<u8>{
        let mut w=ZipWriter::new(Cursor::new(Vec::new()));
        for (name,data) in [("horizon-client.exe",pe()),("horizon-prepare.exe",pe()),("LICENSE",b"license".to_vec()),("research-lock.json",br#"{"minecraft":{"version":"26.3"}}"#.to_vec())] {
            w.start_file(format!("{ROOT}{name}"),SimpleFileOptions::default()).unwrap();w.write_all(&data).unwrap();
        }
        if let Some(extra)=extra{w.start_file(extra,SimpleFileOptions::default()).unwrap();w.write_all(b"unexpected").unwrap();}
        w.finish().unwrap().into_inner()
    }
    fn release(b:&[u8])->Release{Release{build:42,preview:false,sha256:format!("{:x}",Sha256::digest(b)),bytes:b.len() as u64,url:format!("https://github.com/RebelGun222/minecraft-for-rust/releases/download/horizon-26.3-win-42/{WINDOWS_X64_ASSET}")}}
    #[test]fn staged_game_does_not_replace_an_existing_install(){
        let tmp=tempfile::tempdir().unwrap(); let bytes=zip(None);let r=release(&bytes);
        let folder=install_verified(&r,&bytes[..],tmp.path()).unwrap();
        assert!(folder.join("horizon-client.exe").is_file());
        assert_eq!(existing_in(tmp.path(),&r).unwrap(),Some(folder.clone()));
        fs::remove_file(folder.join("horizon-prepare.exe")).unwrap();
        assert_eq!(existing_in(tmp.path(),&r).unwrap(),None);
        assert!(install_verified(&r,&bytes[..],tmp.path()).is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(),1);
    }
    #[test]fn rejects_a_wrong_digest_and_disallowed_archive_without_installing(){
        let tmp=tempfile::tempdir().unwrap();let bytes=zip(None);let mut r=release(&bytes);r.sha256="1".repeat(64);
        assert!(install_verified(&r,&bytes[..],tmp.path()).is_err());
        let archive=zip(Some("AtomicGame263/client.jar"));
        assert!(install_verified(&release(&archive),&archive[..],tmp.path()).is_err());
        assert_eq!(fs::read_dir(tmp.path()).unwrap().count(),0);
    }
    #[test]
    #[ignore = "requires the verified CI candidate archive"]
    fn verified_windows_candidate_installs_without_touching_existing_files(){
        let path=std::env::var_os("ATOMIC_CANDIDATE_ZIP").expect("candidate path");
        let zip=std::fs::read(path).unwrap();
        let mut r=release(&zip);
        assert_eq!(r.sha256,"60ece98b9392b4ce2a03d491c78264169ceb2264de10e6d0cc9a0552856e8a84");
        r.build=1;r.preview=true;r.url=r.canonical_download_url();
        let dir=tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("vanilla-test"),b"unchanged").unwrap();
        let installed=install_verified(&r,&zip[..],dir.path()).unwrap();
        assert_eq!(std::fs::read(dir.path().join("vanilla-test")).unwrap(),b"unchanged");
        assert!(installed.join("horizon-client.exe").is_file());
        assert!(installed.join("horizon-prepare.exe").is_file());
        assert!(!installed.join("horizon-launcher.exe").exists());
    }

}

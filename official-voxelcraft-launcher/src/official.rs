//! Boundary for using a verified official VoxelCraft installation. No engine
//! or upstream executable can be embedded through this module.
#![allow(dead_code)]
use anyhow::{Context,Result,ensure};
#[cfg(not(windows))]
use anyhow::bail;
mod diagnostics;
mod portable;
pub use portable::{DownloadProgress, PortableReady, download_portable};
use sha2::{Digest,Sha256};
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::{self,Read,Write};
use std::path::{Component,Path,PathBuf};
use std::process::{Child,Command,ExitStatus,Stdio};
use std::time::{Duration,Instant};

const MARKER:&str="Atomic/Official-VoxelCraft/profile-v1\nupstream=VoxelCraft/1.11.0 (windows x64)\n";
const COMPONENT:&str="VoxelCraft-1.11.0";
const GAME_NAME:&str="voxelcraft.exe";
const MAX_GAME:u64=64*1024*1024;
// Unchanged app/voxelcraft.exe from the hash-verified official Inno archive.
const GAME_HASH:&str="97301a5d7f4ca98a185ddc2771cbe59d4887f5df7e23c9897b49a9e98b72bf2c";
#[derive(Clone,Debug)]
pub struct Profile { pub root:PathBuf, pub data:PathBuf, standard_game:PathBuf }
pub struct Playing {
    child: Child,
    capture: diagnostics::Capture,
    data: PathBuf,
    managed: bool,
    started: Instant,
    exited: Option<(ExitStatus, Instant)>,
    _lease: File,
}
impl Playing {
    pub fn poll(&mut self) -> Result<Option<String>> {
        if self.exited.is_none() {
            if let Some(status) = self.child.try_wait()? {
                self.exited = Some((status, Instant::now()));
            }
        }
        let Some((status, when)) = self.exited else { return Ok(None); };
        // Do not block the UI or wait indefinitely if another process kept
        // a child-pipe handle open. The read threads still drain both pipes.
        if !self.capture.ready() && when.elapsed() < Duration::from_millis(750) {
            return Ok(None);
        }
        let (report, mut message) = self.capture.render(status, when.duration_since(self.started), self.managed);
        if diagnostics::persist(&self.data, &report).is_err() {
            message.push_str(" Журнал записать не удалось.");
        }
        Ok(Some(message))
    }
}

fn links(m:&Metadata)->bool {
    if m.file_type().is_symlink(){return true}
    #[cfg(windows)] {
        use std::os::windows::fs::MetadataExt;
        m.file_attributes()&0x400!=0
    }
    #[cfg(not(windows))] {false}
}
fn checked_dir(p:&Path)->Result<()> {
    let m=fs::symlink_metadata(p)?;
    ensure!(m.is_dir()&&!links(&m),"Недопустимый путь папки.");
    Ok(())
}
fn check_absolute(path:&Path)->Result<()> {
    ensure!(path.is_absolute()&&!path.components().any(|c|matches!(c,Component::CurDir|Component::ParentDir)),
        "Нужен абсолютный путь.");
    Ok(())
}
fn ancestry(path:&Path)->Result<()> {
    check_absolute(path)?;
    for dir in path.ancestors(){checked_dir(dir)?;}
    Ok(())
}
fn ensure_dir(path:&Path)->Result<bool> {
    let fresh=match fs::create_dir(path) {
        Ok(())=>true,Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>false,Err(e)=>return Err(e.into())
    };
    checked_dir(path)?;
    Ok(fresh)
}
fn regular(path:&Path)->Result<Metadata> {
    let m=fs::symlink_metadata(path)?;
    ensure!(m.is_file()&&!links(&m),"Это не обычный файл.");
    Ok(m)
}
fn small(path:&Path,max:u64)->Result<Vec<u8>> {
    ensure!(regular(path)?.len()<=max,"Файл настроек слишком большой.");
    let mut b=Vec::new(); File::open(path)?.take(max+1).read_to_end(&mut b)?;
    ensure!(b.len() as u64<=max,"Файл настроек изменился.");
    Ok(b)
}
impl Profile {
    pub fn current()->Result<Self>{
        #[cfg(not(windows))]{bail!("Кандидат предназначен только для Windows x64.");}
        #[cfg(windows)]{
            let base=std::env::var_os("LOCALAPPDATA").context("Не найдена папка LOCALAPPDATA.")?;
            Self::open_under(Path::new(&base))
        }
    }
    fn open_under(base:&Path)->Result<Self> {
        ancestry(base)?;
        let atomic=base.join("Atomic");
        ensure_dir(&atomic)?;
        let root=atomic.join(COMPONENT);
        let fresh=ensure_dir(&root)?;
        let owner=root.join(".atomic-voxelcraft-profile");
        if fresh {
            let mut file=OpenOptions::new().write(true).create_new(true).open(&owner)?;
            file.write_all(MARKER.as_bytes())?;
            file.sync_all()?;
        }
        ensure!(small(&owner,MARKER.len() as u64).ok().as_deref()==Some(MARKER.as_bytes()),
                "Atomic не будет использовать неизвестную папку профиля.");
        let data=root.join("game");
        ensure_dir(&data)?;
        Ok(Self{root,data,standard_game:base.join("Programs").join("VoxelCraft").join(GAME_NAME)})
    }
    pub fn selection(&self)->Option<PathBuf> {
        let value=String::from_utf8(small(&self.root.join("installation-path.txt"),8192).ok()?).ok()?;
        let path=PathBuf::from(value);
        check_absolute(&path).ok().map(|()|path)
    }
    pub fn runtime(&self) -> PathBuf { self.root.join("runtime") }
    pub fn has_runtime(&self) -> bool { fs::symlink_metadata(self.runtime()).is_ok() }
    pub fn game_path(&self)->PathBuf {
        if let Some(selected) = self.selection().filter(|p| p.is_file()) { return selected; }
        if self.has_runtime() { return self.runtime().join(GAME_NAME); }
        self.selection().unwrap_or_else(|| self.standard_game.clone())
    }
    pub fn select(&self,choice:PathBuf)->Result<()> {
        let p=self.root.join("installation-path.txt");
        if p.try_exists()? { regular(&p)?; }
        verified_game(&choice)?;
        let value=choice.to_str().context("Путь к игре не удалось записать.")?;
        let mut tmp=tempfile::NamedTempFile::new_in(&self.root)?;
        tmp.write_all(value.as_bytes())?;
        tmp.as_file().sync_all()?;
        tmp.persist(p).context("Не удалось сохранить путь к установке.")?;
        Ok(())
    }
    fn lock(&self)->Result<File> {
        ancestry(&self.data)?;
        let lock=self.root.join(".atomic-game-window");
        if lock.try_exists()? { regular(&lock)?; }
        let file=OpenOptions::new().read(true).write(true).create(true).open(&lock)?;
        file.try_lock().map_err(|e|anyhow::anyhow!(e)).context("Игра уже запущена или скачивается в другом окне Atomic.")?;
        Ok(file)
    }
    pub fn play(&self)->Result<Playing> {
        let lease=self.lock()?;
        let exe=self.game_path();
        let managed = self.runtime().join(GAME_NAME);
        let (mut command, managed) = if exe == managed {
            portable::verified_runtime(&self.runtime()).context("Файлы игры неполны или изменились. Нажми «Проверить файлы».")?;
            (game_command(&exe, &self.data, true)?, true)
        } else {
            // An explicit legacy path remains useful. If it is broken but we
            // have our own checked copy, open the same stock game from there.
            game_command(&exe, &self.data, false).map(|cmd| (cmd,false)).or_else(|earlier| {
                if !self.has_runtime() { return Err(earlier); }
                portable::verified_runtime(&self.runtime()).context("Файлы игры неполны или изменились. Нажми «Проверить файлы».")?;
                Ok((game_command(&managed, &self.data, true)?, true))
            })?
        };
        command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        #[cfg(windows)] {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x0800_0000);
        }
        let started = Instant::now();
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(error) => {
                let report = diagnostics::spawn_error(&error, managed);
                let note = if diagnostics::persist(&self.data,&report).is_ok() { "Открой «Журнал запуска»." }
                    else { "Журнал запуска записать не удалось." };
                return Err(error).with_context(|| format!("Windows не запустила официальный VoxelCraft. {note}"));
            }
        };
        let capture = diagnostics::Capture::attach(&mut child);
        Ok(Playing { child, capture, data: self.data.clone(), managed, started, exited: None, _lease: lease })
    }
    pub fn open_launch_report(&self) -> Result<Child> {
        let path = diagnostics::path_for_open(&self.data)?;
        #[cfg(windows)] {
            let windows = PathBuf::from(std::env::var_os("SystemRoot").context("Не найдена папка Windows.")?);
            check_absolute(&windows)?;
            let system_notepad = windows.join("System32").join("notepad.exe");
            let editor = if system_notepad.is_file() { system_notepad } else { windows.join("notepad.exe") };
            return Command::new(editor).arg(path).spawn()
                .context("Не удалось открыть журнал в Блокноте. Он находится в папке игры.");
        }
        #[cfg(not(windows))] {
            let _ = path;
            bail!("Открытие журнала поддерживается в Windows.")
        }
    }
    pub fn open_folder(&self)->Result<Child> {
        ancestry(&self.data)?;
        #[cfg(windows)]{
            let windows=PathBuf::from(std::env::var_os("SystemRoot").context("Не найдена папка Windows.")?);
            check_absolute(&windows)?;
            return Command::new(windows.join("explorer.exe"))
                .arg(&self.data).spawn().context("Не получилось открыть папку игры.");
        }
        #[cfg(not(windows))]{bail!("Папка поддерживается в Windows.");}
    }
}
fn digest_file(path:&Path,max:u64,exact:Option<u64>)->Result<String> {
    let m=regular(path)?;
    ensure!(m.len()>0&&m.len()<=max&&exact.is_none_or(|x|x==m.len()),"Размер файла не совпадает.");
    let mut buf=[0;65536];
    let mut file=File::open(path)?.take(max+1);
    let mut hash=Sha256::new();
    let mut count=0u64;
    loop {
        let n=file.read(&mut buf)?;
        if n==0{break}
        count+=n as u64;
        hash.update(&buf[..n]);
    }
    ensure!(count==m.len(),"Файл изменился во время проверки.");
    Ok(format!("{:x}",hash.finalize()))
}
fn verified_game(path:&Path)->Result<()> {
    let parent=path.parent().context("Не найдена папка установки.")?;
    ancestry(parent).context("Установка VoxelCraft не найдена. Скачай или укажи её.")?;
    let hash=digest_file(path,MAX_GAME,None).context("Файл VoxelCraft не найден или недоступен.")?;
    let expected=GAME_HASH;
    ensure!(hash==expected,"Нужен неизменённый официальный VoxelCraft 1.11.0. Файл другой версии или повреждён.");
    Ok(())
}
fn game_command(exe:&Path,data:&Path,managed:bool)->Result<Command> {
    verified_game(exe)?;
    ancestry(data)?;
    let mut c=Command::new(exe);
    // Documented official options; no forced world or dedicated server.
    c.current_dir(exe.parent().unwrap()).arg("--data-dir").arg(data);
    if managed { c.arg("--no-update-check"); }
    Ok(c)
}
#[cfg(not(windows))]
pub fn get_https(_:&str,_:u64,_:&str,_:&mut (impl Write + ?Sized))->Result<()> {bail!("Требуется Windows.");}
#[cfg(windows)]
pub fn get_https(url:&str,cap:u64,timeout:&str,out:&mut (impl Write + ?Sized))->Result<()> {
    use std::os::windows::process::CommandExt;
    let windows=PathBuf::from(std::env::var_os("SystemRoot").context("Не найдена папка Windows.")?);
    check_absolute(&windows)?;
    let mut child=Command::new(windows.join("System32").join("curl.exe")).creation_flags(0x0800_0000)
        .args(["-q","--fail","--silent","--show-error","--location","--max-redirs","3",
               "--proto","=https","--proto-redir","=https","--connect-timeout","10",
               "--max-time",timeout,"--max-filesize",&cap.to_string(),"--user-agent","Atomic-Official/1","--",url])
        .stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()
        .context("Не удалось запустить системный curl.exe.")?;
    let n=io::copy(&mut child.stdout.take().unwrap().take(cap+1),out);
    if !matches!(n,Ok(x) if x<=cap){ let _=child.kill(); }
    let status=child.wait()?;
    ensure!(status.success()&&n?<=cap,"Загрузка с GitHub не завершилась. Попробуй ещё раз.");
    Ok(())
}
#[cfg(windows)]
pub fn choose_game()->Result<Option<PathBuf>> {
    use std::{ffi::OsString,os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{
        CommDlgExtendedError,GetOpenFileNameW,OPENFILENAMEW,OFN_FILEMUSTEXIST,OFN_NOCHANGEDIR,OFN_PATHMUSTEXIST
    };
    let filter:Vec<u16>="VoxelCraft\0voxelcraft.exe\0Исполняемые файлы\0*.exe\0\0".encode_utf16().collect();
    let title:Vec<u16>="Выбери официальный voxelcraft.exe\0".encode_utf16().collect();
    let mut buf=[0u16;32768];
    let mut ofn:OPENFILENAMEW=unsafe{std::mem::zeroed()};
    ofn.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;
    ofn.lpstrFilter=filter.as_ptr();
    ofn.lpstrFile=buf.as_mut_ptr();
    ofn.nMaxFile=buf.len() as u32;
    ofn.lpstrTitle=title.as_ptr();
    ofn.Flags=OFN_FILEMUSTEXIST|OFN_NOCHANGEDIR|OFN_PATHMUSTEXIST;
    let ok=unsafe{GetOpenFileNameW(&mut ofn)};
    if ok==0 {
        ensure!(unsafe{CommDlgExtendedError()}==0,"Windows не открыла диалог выбора файла.");
        return Ok(None);
    }
    let len=buf.iter().position(|&x|x==0).unwrap_or(buf.len());
    Ok(Some(PathBuf::from(OsString::from_wide(&buf[..len]))))
}
#[cfg(not(windows))]
pub fn choose_game()->Result<Option<PathBuf>>{bail!("Выбор игры поддерживается в Windows.");}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn only_a_new_owned_profile_is_written_and_existing_install_untouched(){
        let r=tempfile::tempdir().unwrap();
        let programs=r.path().join("Programs/VoxelCraft");
        fs::create_dir_all(&programs).unwrap();
        let stock=programs.join(GAME_NAME);
        fs::write(&stock,b"not our executable").unwrap();
        let legacy=r.path().join("Atomic/standalone");
        fs::create_dir_all(&legacy).unwrap();
        fs::write(legacy.join("keep"),b"stable data").unwrap();
        let p=Profile::open_under(r.path()).unwrap();
        assert_eq!(p.game_path(),stock);
        assert!(p.data.starts_with(r.path().join("Atomic").join(COMPONENT)));
        assert!(p.play().is_err());
        assert_eq!(fs::read(stock).unwrap(),b"not our executable");
        assert_eq!(fs::read(legacy.join("keep")).unwrap(),b"stable data");
        assert!(p.select(programs.join(GAME_NAME)).is_err());
    }
    #[test]
    fn discovers_the_managed_runtime_instead_of_requiring_an_installer() {
        let home = tempfile::tempdir().unwrap();
        let profile = Profile::open_under(home.path()).unwrap();
        let runtime = profile.root.join("runtime");
        fs::create_dir(&runtime).unwrap();
        let candidate = runtime.join("voxelcraft.exe");
        fs::write(&candidate, b"place holder for path selection only").unwrap();
        assert_eq!(profile.game_path(), candidate);
        assert!(profile.play().is_err(), "path selection does not authorize an unverified executable");
    }

    #[test]
    fn no_two_launchers_can_hold_the_game_lease(){
        let r=tempfile::tempdir().unwrap();
        let profile=Profile::open_under(r.path()).unwrap();
        let holding=profile.lock().unwrap();
        assert!(profile.lock().is_err());
        drop(holding);
        assert!(profile.lock().is_ok());
    }
    #[test]
    fn refuses_unknown_preview_profile_without_writing_its_data() {
        let r = tempfile::tempdir().unwrap();
        let wrong = r.path().join("Atomic").join(COMPONENT);
        fs::create_dir_all(&wrong).unwrap();
        assert!(Profile::open_under(r.path()).is_err());
        assert!(!wrong.join("game").exists());
    }
}

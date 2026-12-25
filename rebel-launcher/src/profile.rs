use anyhow::{Result,ensure,Context};
use image::{RgbaImage,io::Reader};
use serde_json::{Map,Value,json};
use std::{fs::{self,File},io::{Cursor,Read,Write},path::{Path,PathBuf}};

pub struct Profile{
    pub nick:String,
    #[cfg(test)]
    pub ram:u32,
    doc:Map<String,Value>,
    root:Option<PathBuf>,
}
pub fn valid_nick(s:&str)->bool{
    (3..=16).contains(&s.len())&&s.as_bytes().iter().all(|c|c.is_ascii_alphanumeric()||*c==b'_')
}
pub fn png_skin(data:&[u8])->Result<RgbaImage>{
    ensure!((8..=256*1024).contains(&data.len()),"PNG слишком большой или пустой");
    let r=Reader::with_format(Cursor::new(data),image::ImageFormat::Png);
    ensure!(matches!(r.into_dimensions()?,(64,32|64)),"Нужен PNG 64×64 или 64×32");
    Ok(image::load_from_memory_with_format(data,image::ImageFormat::Png)?.into_rgba8())
}
fn read_small(path:&Path,limit:u64)->Result<Vec<u8>>{
    let mut b=Vec::new();File::open(path)?.take(limit+1).read_to_end(&mut b)?;
    ensure!(b.len() as u64<=limit,"Файл слишком большой");Ok(b)
}
impl Profile{
    fn storage()->Option<PathBuf>{
        #[cfg(windows)]
        let p=std::env::var_os("APPDATA").map(PathBuf::from);
        #[cfg(not(windows))]
        let p=std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".config"));
        p.filter(|p|p.is_absolute()).map(|p|p.join(rebel_launcher::distribution::PROFILE))
    }
    pub fn load()->Self{
        let root=Self::storage();
        let doc=root.as_ref().and_then(|p|read_small(&p.join("settings.json"),64*1024).ok()).and_then(|v|serde_json::from_slice::<Map<String,Value>>(&v).ok()).unwrap_or_default();
        let nick=doc.get("Nickname").and_then(Value::as_str).filter(|n|valid_nick(n)).unwrap_or("Player").to_owned();
        #[cfg(test)]
        let ram=doc.get("RAM").and_then(Value::as_u64).filter(|n|(1024..=12288).contains(n)&&n%512==0).unwrap_or(5632)as u32;
        Self{root,doc,nick,#[cfg(test)] ram}
    }
    fn dir(&self)->Result<&Path>{self.root.as_deref().context("Не найдена папка настроек Atomic")}
    fn write(&self,name:&str,data:&[u8])->Result<()>{
        let dir=self.dir()?;
        fs::create_dir_all(dir)?;
        let mut t=tempfile::NamedTempFile::new_in(dir)?;
        t.write_all(data)?;t.as_file().sync_all()?;
        t.persist(dir.join(name))?;
        Ok(())
    }
    fn save_doc(&self,doc:&Map<String,Value>)->Result<()>{
        self.write("settings.json",&serde_json::to_vec_pretty(doc)?)
    }
    pub fn set_nick(&mut self,nick:&str)->Result<()>{
        ensure!(valid_nick(nick),"Ник: 3–16 символов, латиница, цифры, _");
        let mut doc=self.doc.clone();doc.insert("Nickname".into(),json!(nick));self.save_doc(&doc)?;
        self.doc=doc;self.nick=nick.to_owned();Ok(())
    }
    #[cfg(test)]
    pub fn set_ram(&mut self,ram:u32)->Result<()>{
        ensure!((1024..=12288).contains(&ram)&&ram%512==0,"Некорректный размер памяти");
        let mut doc=self.doc.clone();doc.insert("RAM".into(),json!(ram));self.save_doc(&doc)?;
        self.doc=doc;self.ram=ram;Ok(())
    }
    pub fn preview(&self)->Option<RgbaImage>{
        if self.doc.get("Skin").and_then(Value::as_str).is_none_or(str::is_empty){return None}
        let root=self.dir().ok()?;
        png_skin(&read_small(&root.join("skin.png"),256*1024).ok()?).ok()
    }
    pub fn set_skin(&mut self,path:&Path)->Result<RgbaImage>{
        let data=read_small(path,256*1024)?;
        let img=png_skin(&data)?;
        let target=self.dir()?.join("skin.png");
        self.write("skin.png",&data)?;
        let mut doc=self.doc.clone();doc.insert("Skin".into(),json!(target.to_string_lossy()));self.save_doc(&doc)?;
        self.doc=doc;Ok(img)
    }
    pub fn clear_skin(&mut self)->Result<()>{
        let mut doc=self.doc.clone();doc.insert("Skin".into(),json!(""));self.save_doc(&doc)?;self.doc=doc;
        let p=self.dir()?.join("skin.png");
        match fs::remove_file(p){Ok(())=>Ok(()),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>Ok(()),Err(e)=>Err(e.into())}
    }
}
#[cfg(windows)]
pub fn pick_png()->Option<PathBuf>{
    use std::{ffi::OsString,os::windows::ffi::OsStringExt};
    use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW,OPENFILENAMEW,OFN_FILEMUSTEXIST,OFN_PATHMUSTEXIST,OFN_NOCHANGEDIR};
    let filter:Vec<u16>="PNG\0*.png\0\0".encode_utf16().collect();
    let title:Vec<u16>="Выбрать PNG-скин\0".encode_utf16().collect();
    let mut file=[0u16;4096];
    let mut dialog:OPENFILENAMEW=unsafe{std::mem::zeroed()};
    dialog.lStructSize=std::mem::size_of::<OPENFILENAMEW>() as u32;
    dialog.lpstrFilter=filter.as_ptr();dialog.lpstrTitle=title.as_ptr();
    dialog.lpstrFile=file.as_mut_ptr();dialog.nMaxFile=file.len() as u32;
    dialog.Flags=OFN_FILEMUSTEXIST|OFN_PATHMUSTEXIST|OFN_NOCHANGEDIR;
    // All wide string buffers are alive for this synchronous native call.
    if unsafe{GetOpenFileNameW(&mut dialog)}==0{return None}
    let end=file.iter().position(|&x|x==0)?;
    Some(PathBuf::from(OsString::from_wide(&file[..end])))
}
#[cfg(not(windows))]
pub fn pick_png()->Option<PathBuf>{None}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]fn nick_matches_existing_launcher_rules(){assert!(valid_nick("RebelGun_222"));assert!(!valid_nick("ЯPlayer"));assert!(!valid_nick("a b"));assert!(!valid_nick("xx"));}
    #[test]fn validates_png_dimensions_before_decode(){
        for (w,h,valid) in [(64,64,true),(64,32,true),(128,128,false)]{
            let p=image::RgbaImage::new(w,h);let mut b=Cursor::new(Vec::new());
            image::DynamicImage::ImageRgba8(p).write_to(&mut b,image::ImageFormat::Png).unwrap();
            assert_eq!(png_skin(&b.into_inner()).is_ok(),valid);
        }
    }
    #[test]fn ram_changes_keep_profile_and_reject_invalid_steps(){
        let temp=tempfile::tempdir().unwrap();
        let mut p=Profile{nick:"Player".into(),ram:5632,doc:json!({"Nickname":"Player"}).as_object().unwrap().clone(),root:Some(temp.path().to_owned())};
        for ram in [1024,1536,12288] {
            p.set_ram(ram).unwrap();
            for invalid in [512,1234,12800] {assert!(p.set_ram(invalid).is_err());}
            let doc:Value=serde_json::from_slice(&fs::read(temp.path().join("settings.json")).unwrap()).unwrap();
            assert_eq!(doc["RAM"],ram);assert_eq!(doc["Nickname"],"Player");assert_eq!(p.ram,ram);
        }
    }
    #[test]fn preserves_legacy_settings_keys_when_editing_nickname(){
        let temp=tempfile::tempdir().unwrap();
        let mut p=Profile{nick:"Player".into(),ram:5632,doc:json!({"Path":"external-reference","RAM":5632}).as_object().unwrap().clone(),root:Some(temp.path().to_owned())};
        p.set_nick("RebelGun").unwrap();
        let doc:Value=serde_json::from_slice(&fs::read(temp.path().join("settings.json")).unwrap()).unwrap();
        assert_eq!(doc["Path"],"external-reference");assert_eq!(doc["Nickname"],"RebelGun");
    }
}

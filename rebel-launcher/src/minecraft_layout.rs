use std::{fs::File,io::Read,path::{Path,PathBuf}};
const GAME_VERSION:&str="26.3";

#[derive(Clone,Debug,PartialEq,Eq)]
enum State { MissingRoot, MissingVersion, MissingAssets, Found }
pub struct Layout { pub root:Option<PathBuf>, state:State }
impl Layout {
    pub fn found(&self)->bool{self.state==State::Found}
    pub fn label(&self)->&'static str{
        match self.state{
            State::MissingRoot=>"Стандартная папка .minecraft не найдена.",
            State::MissingVersion=>"В стандартной папке не найдена полная версия 26.3.",
            State::MissingAssets=>"Версия 26.3 найдена, но папки ресурсов, индекс или библиотеки неполные.",
            State::Found=>"Версия 26.3 и папки ресурсов найдены. Файлы не менялись.",
        }
    }
}
fn read_json(path:&Path)->Option<serde_json::Value>{
    let mut b=Vec::new();File::open(path).ok()?.take(1048577).read_to_end(&mut b).ok()?;
    if b.len()>1048576{return None;}
    serde_json::from_slice(&b).ok()
}
fn probe(root:PathBuf)->Layout{
    let info=|state|Layout{root:Some(root.clone()),state};
    if !root.is_dir(){return info(State::MissingRoot);}
    let profile=root.join("versions").join(GAME_VERSION);
    if !profile.join(format!("{GAME_VERSION}.jar")).is_file(){return info(State::MissingVersion);}
    let Some(version)=read_json(&profile.join(format!("{GAME_VERSION}.json")))else{return info(State::MissingVersion)};
    if version["id"].as_str()!=Some(GAME_VERSION){return info(State::MissingVersion);}
    let Some(index)=version["assetIndex"]["id"].as_str().filter(|s|!s.is_empty()&&s.len()<=64&&s.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'-'||c==b'_')) else {return info(State::MissingAssets)};
    if !root.join("assets/indexes").join(format!("{index}.json")).is_file()
        ||!root.join("assets/objects").is_dir()||!root.join("libraries").is_dir(){return info(State::MissingAssets);}
    info(State::Found)
}
pub fn probe_default()->Layout{
    #[cfg(windows)]
    let folder=std::env::var_os("APPDATA").map(PathBuf::from);
    #[cfg(not(windows))]
    let folder:Option<PathBuf>=None;
    folder.filter(|p|p.is_absolute()).map(|p|probe(p.join(".minecraft"))).unwrap_or(Layout{root:None,state:State::MissingRoot})
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn detects_standard_26_3_without_reading_or_copying_the_jar(){
        let temp=tempfile::tempdir().unwrap();
        let root=temp.path();let version=root.join("versions/26.3");
        std::fs::create_dir_all(&version).unwrap();
        std::fs::write(version.join("26.3.jar"),b"fixture; not read").unwrap();
        std::fs::write(version.join("26.3.json"),br#"{"id":"26.3","assetIndex":{"id":"34"}}"#).unwrap();
        assert_eq!(probe(root.into()).state,State::MissingAssets);
        for d in ["assets/indexes","assets/objects","libraries"]{std::fs::create_dir_all(root.join(d)).unwrap();}
        std::fs::write(root.join("assets/indexes/34.json"),b"{}").unwrap();
        assert_eq!(probe(root.into()).state,State::Found);
        assert_eq!(std::fs::read(version.join("26.3.jar")).unwrap(),b"fixture; not read");
    }
}

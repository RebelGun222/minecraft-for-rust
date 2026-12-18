use anyhow::{Context,Result,ensure};
use serde_json::{Value,json};
use std::{fs,path::{Path,PathBuf},io::{self,Write}};

const ID:&str="26.4.1-Rust";

pub fn install(root:Option<&String>)->Result<()> {
    let mut game=match root{
        Some(p)=>PathBuf::from(p),
        None=>PathBuf::from(std::env::var_os("APPDATA").context("Missing APPDATA")?).join(".minecraft"),
    };
    if root.is_none(){
        print!("TLauncher game directory [{}] (Enter for default): ",game.display());
        io::stdout().flush()?;
        let mut line=String::new();
        io::stdin().read_line(&mut line)?;
        let line=line.trim().trim_matches('"');
        if !line.is_empty(){game=PathBuf::from(line)}
    }
    let exe=std::env::current_exe()?;
    let bootstrap=exe.with_file_name("bootstrap.jar");
    ensure!(bootstrap.is_file(),"Extract the full ZIP first (missing bootstrap.jar)");
    let dir=setup(&game,&exe,&bootstrap)?;
    println!("Installed {}. Restart TLauncher and select {ID}.",dir.display());
    Ok(())
}

fn setup(game:&Path,exe:&Path,bootstrap:&Path)->Result<PathBuf>{
    let versions=game.join("versions");
    let base=versions.join("26.4.1");
    ensure!(base.join("26.4.1.jar").is_file(),"Install 26.4.1 first or check the game folder");
    let source=fs::read_to_string(base.join("26.4.1.json"))?;
    let info:Value=serde_json::from_str(source.trim_start_matches('\u{feff}'))?;
    ensure!(info["id"]=="26.4.1","Wrong game version");
    let mut profile=json!({
        "id":ID,"mainClass":"rustclient.Bootstrap","type":"release",
        "libraries":[],"arguments":{"game":["--rust"],"jvm":["-cp","${classpath}"]}
    });
    for key in ["javaVersion","assets","assetIndex","time","releaseTime"]{
        if !info[key].is_null(){profile[key]=info[key].clone();}
    }
    let dest=versions.join(ID);
    let marker=dest.join(".rust-profile");
    if dest.exists(){
        ensure!(fs::read_to_string(&marker).is_ok_and(|s|s.trim()=="minecraft-for-rust"),"Existing folder is not managed by this installer");
    }else{
        fs::create_dir(&dest)?;
        fs::write(marker,"minecraft-for-rust")?;
    }
    fs::copy(bootstrap,dest.join(format!("{ID}.jar")))?;
    fs::copy(exe,dest.join("minecraft-rust.exe"))?;
    fs::write(dest.join(format!("{ID}.json")),serde_json::to_vec_pretty(&profile)?)?;
    Ok(dest)
}

#[test]
fn isolated_profile(){
    let root=std::env::temp_dir().join(format!("rust-launch-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    let base=root.join("versions/26.4.1");
    fs::create_dir_all(&base).unwrap();
    let jar=base.join("26.4.1.jar");
    fs::write(&jar,"original").unwrap();
    fs::write(base.join("26.4.1.json"),r#"{"id":"26.4.1","downloads":{"client":{}}}"#).unwrap();
    let dest=setup(&root,&jar,&jar).unwrap();
    let profile:Value=serde_json::from_slice(&fs::read(dest.join("26.4.1-Rust.json")).unwrap()).unwrap();
    assert_eq!(profile["mainClass"],"rustclient.Bootstrap");
    assert!(profile.get("downloads").is_none());
    fs::write(dest.join("server.txt"),"keep").unwrap();
    setup(&root,&jar,&jar).unwrap();
    assert_eq!(fs::read_to_string(dest.join("server.txt")).unwrap(),"keep");
    assert_eq!(fs::read_to_string(jar).unwrap(),"original");
    fs::remove_dir_all(root).unwrap();
}

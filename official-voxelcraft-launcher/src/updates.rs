use anyhow::{Context,Result,ensure};
use serde_json::Value;
use std::sync::mpsc::{self,Receiver,TryRecvError};
use crate::official::get_https;
const FEED:&str="https://api.github.com/repos/RebelGun222/minecraft-for-rust/releases?per_page=30";
const REPO:&str="https://github.com/RebelGun222/minecraft-for-rust";
const PREFIX:&str="atomic-standalone-win-";
fn latest(bytes:&[u8])->Result<Option<u64>> {
    let v:Value=serde_json::from_slice(bytes)?;
    let rows=v.as_array().context("Invalid GitHub release list")?;
    ensure!(rows.len()<=30,"Unexpected number of releases");
    let mut found=std::collections::BTreeSet::new();
    for row in rows {
        if row["draft"].as_bool()!=Some(false)||row["prerelease"].as_bool()!=Some(false){continue}
        let Some(s)=row["tag_name"].as_str().and_then(|s|s.strip_prefix(PREFIX)) else{continue};
        let Ok(n)=s.parse::<u64>() else{continue};
        if n==0||s!=n.to_string(){continue}
        let Some(assets)=row["assets"].as_array() else{continue};
        let exe=assets.iter().filter(|a|a["name"].as_str()==Some("Atomic.exe")).collect::<Vec<_>>();
        let [file]=exe.as_slice() else{continue};
        let Some(hash)=file["digest"].as_str().and_then(|d|d.strip_prefix("sha256:")) else{continue};
        if hash.len()!=64||!hash.bytes().all(|c|c.is_ascii_digit()||matches!(c,b'a'..=b'f')){continue}
        if file["state"].as_str()!=Some("uploaded")||!(512..=32*1024*1024).contains(&file["size"].as_u64().unwrap_or(0)){continue}
        let canonical=format!("{REPO}/releases/download/{PREFIX}{n}/Atomic.exe");
        if file["browser_download_url"].as_str()!=Some(&canonical){continue}
        ensure!(found.insert(n),"Duplicate stable release number");
    }
    Ok(found.last().copied())
}
pub struct Updates { pending:Option<Receiver<Result<Option<u64>>>>, pub status:String }
impl Updates{
    pub fn new()->Self{
        let mut u=Self{pending:None,status:String::new()};
        u.check();u
    }
    pub fn ready(&self)->bool{self.pending.is_none()}
    pub fn check(&mut self){
        if !self.ready(){return}
        let(tx,rx)=mpsc::sync_channel(1);
        std::thread::spawn(move||{
            let mut out=Vec::new();
            let result=get_https(FEED,512*1024,"15",&mut out).and_then(|()|latest(&out));
            let _=tx.send(result);
        });
        self.pending=Some(rx);self.status="Проверяем GitHub Releases…".into();
    }
    pub fn poll(&mut self) {
        let Some(rx)=&self.pending else{return};
        let result=match rx.try_recv(){
            Ok(v)=>v,Err(TryRecvError::Empty)=>return,
            Err(TryRecvError::Disconnected)=>Err(anyhow::anyhow!("Check stopped")),
        };
        self.pending=None;
        self.status=match result{
            Ok(Some(n))=>format!("Стабильный Atomic: №{n}. Эта отдельная сборка не заменяется автоматически."),
            Ok(None)=>"Стабильных сборок в Releases не найдено.".into(),
            Err(_)=>"Не удалось проверить обновления. Попробуй ещё раз.".into(),
        };
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    use serde_json::json;
    #[test]
    fn exact_stable_channel_ignores_drafts_foreign_urls_and_duplicates(){
        fn release(n:u64)->Value{
            json!({"tag_name":format!("{PREFIX}{n}"),"draft":false,"prerelease":false,
                  "assets":[{"name":"Atomic.exe","state":"uploaded","size":512,
                              "digest":format!("sha256:{}","b".repeat(64)),
                              "browser_download_url":format!("{REPO}/releases/download/{PREFIX}{n}/Atomic.exe")}]})
        }
        let mut foreign=release(999);
        foreign["assets"][0]["browser_download_url"]="https://example.test/Atomic.exe".into();
        let mut draft=release(822); draft["draft"]=true.into();
        let bytes=serde_json::to_vec(&json!([release(819),release(821),foreign,draft])).unwrap();
        assert_eq!(latest(&bytes).unwrap(),Some(821));
        assert!(latest(&serde_json::to_vec(&json!([release(821),release(821)])).unwrap()).is_err());
        assert_eq!(latest(b"[]").unwrap(),None);
    }
}

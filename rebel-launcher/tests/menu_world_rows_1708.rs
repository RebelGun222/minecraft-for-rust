#![cfg(feature="candidate-world-rows264")]
#![allow(dead_code)]
#[path="../src/client_menu/model.rs"] mod model;
#[path="../src/client_menu/store.rs"] mod store;
use std::{fs,fs::{File,FileTimes},io::Write,time::{UNIX_EPOCH,Duration}};
#[test]
fn own_creative_survival_and_legacy_share_real_mtime_order_without_modifying_saves(){
    let t=tempfile::tempdir().unwrap();
    let a=store::create_world_with_seed(t.path(),"Created first",false,2).unwrap();
    let b=store::create_world_with_seed(t.path(),"Created second",true,42).unwrap();
    let legacy=t.path().join("default.json");atomic_client::World::starter().save(&legacy).unwrap();
    let times=[(&a.path,1705000000),(&legacy,1704000000),(&b.path,1703000000)];
    let mut before=vec![];
    for (p,s) in &times{File::options().write(true).open(p).unwrap().set_times(FileTimes::new().set_modified(UNIX_EPOCH+Duration::from_secs(*s))).unwrap();before.push(fs::read(p).unwrap());}
    let list=store::playable_worlds(t.path()).unwrap();
    assert_eq!(list.iter().map(|w|&w.path).collect::<Vec<_>>(),[&a.path,&legacy,&b.path]);
    for (i,w) in list.iter().enumerate(){
        let j:serde_json::Value=serde_json::from_slice(&before[i]).unwrap();
        assert_eq!(w.facts.schema,j["version"].as_u64().map(|v|v as u16));
        assert_eq!(w.facts.modified,Some(UNIX_EPOCH+Duration::from_secs(times[i].1)));
        assert_eq!(w.facts.folder,["world-0001","default.json","world-0002"][i]);
        assert_eq!(before[i],fs::read(&w.path).unwrap());
        for l in [model::Lang::En,model::Lang::Ru] {
            let text=w.details(l);assert!(text.contains(&w.facts.folder)&&text.contains("202")&&text.contains("Atomic v")&&!text.contains("26.4"));
        }
    }
}
#[test]
fn header_observes_only_root_version_with_bounded_io_and_list_has_no_write_side_effects(){
    let t=tempfile::tempdir().unwrap();let probe=t.path().join("world.json");
    for (bytes,expected) in [
       (r#"{"terrain":{"version":99},"version":9,"payload":"x"}"#,Some(9)),
       (r#"{"terrain":{"version":99},"other":42}"#,None),
       (r#"{"version":-1}"#,None),(r#"{"version":"9"}"#,None),
       (r#"{"version":999999}"#,None)
    ]{fs::write(&probe,bytes).unwrap();assert_eq!(store::world_facts::Facts::read(&probe,false).schema,expected);}
    let mut file=File::create(&probe).unwrap();write!(file,"{{\"unrelated\":\"{}\",\"version\":9}}","a".repeat(9000)).unwrap();
    assert_eq!(store::world_facts::Facts::read(&probe,false).schema,None);
    // A newer declared number never becomes proof that it can be played.
    fs::write(&probe,r#"{"version":999,"rest":[1]}"#).unwrap();
    assert_eq!(store::world_facts::Facts::read(&probe,false).schema,Some(999));
    #[cfg(unix)] {let link=t.path().join("link.json");std::os::unix::fs::symlink(&probe,&link).unwrap();
      assert!(store::world_facts::Facts::read(&link,false).modified.is_none());}
}

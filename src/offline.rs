use std::{collections::BTreeMap,io::Read,path::PathBuf};
use anyhow::{Context,Result,ensure};

// Local tile codes. Classic Flat's original layer sequence is bedrock, dirt twice, grass.
// Bedrock has a placeholder texture until its original material is connected.
pub const FLAT_TILES:[u8;4]=[3,2,2,1];
pub const LIMIT:usize=16_384;
pub type Edits=BTreeMap<[i32;3],u8>;

pub fn save_path()->Result<PathBuf>{
    if let Some(override_path)=std::env::var_os("MC_OFFLINE_SAVE") {return Ok(override_path.into());}
    let root=if cfg!(windows) {std::env::var_os("LOCALAPPDATA").map(PathBuf::from)}
        else {std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).or_else(||
            std::env::var_os("HOME").map(|h|PathBuf::from(h).join(".local/share")))};
    Ok(root.context("User data directory not found")?.join("MinecraftRust").join("classic-flat-v1.json"))
}

pub fn load(path:&std::path::Path)->Result<Edits>{
    let file=match std::fs::File::open(path) {
        Ok(f)=>f,
        Err(e) if e.kind()==std::io::ErrorKind::NotFound=>return Ok(Edits::new()),
        Err(e)=>return Err(e.into()),
    };
    let mut bytes=Vec::new();
    file.take(1_048_577).read_to_end(&mut bytes)?;
    ensure!(bytes.len()<=1_048_576,"Preview save too large");
    let rows:Vec<[i32;4]>=serde_json::from_slice(&bytes)?;
    ensure!(rows.len()<=LIMIT,"Too many preview edits");
    let mut edits=Edits::new();
    for [x,y,z,tile] in rows {
        ensure!((0..128).contains(&x)&&(0..512).contains(&y)&&(0..128).contains(&z)&&(0..=10).contains(&tile),"Invalid saved block");
        ensure!(edits.insert([x,y,z],tile as u8).is_none(),"Duplicate saved block");
    }
    Ok(edits)
}

pub fn store(path:&std::path::Path,edits:&Edits)->Result<()> {
    let dir=path.parent().filter(|p|!p.as_os_str().is_empty()).context("Missing save directory")?;
    std::fs::create_dir_all(dir)?;
    let rows=edits.iter().map(|([x,y,z],tile)|[*x,*y,*z,i32::from(*tile)]).collect::<Vec<_>>();
    let payload=serde_json::to_vec(&rows)?;
    let tmp=path.with_file_name(format!(".classic-flat-{}.tmp",std::process::id()));
    std::fs::write(&tmp,payload)?;
    std::fs::rename(tmp,path)?;
    Ok(())
}

#[test]
fn no_network_save_roundtrip_and_bad_file_is_not_overwritten(){
    let root=std::env::temp_dir().join(format!("minecraft-flat-test-{}",std::process::id()));
    let path=root.join("world.json");
    assert!(load(&path).unwrap().is_empty());
    let mut edits=Edits::from([([2,4,3],8),([2,3,2],0)]);
    store(&path,&edits).unwrap();
    edits.insert([1,3,2],9);
    store(&path,&edits).unwrap();
    assert_eq!(load(&path).unwrap(),edits);
    std::fs::write(&path,"[[5,4,3,999]]").unwrap();
    assert!(load(&path).is_err());
    assert_eq!(std::fs::read_to_string(&path).unwrap(),"[[5,4,3,999]]");
    let _=std::fs::remove_dir_all(root);
}

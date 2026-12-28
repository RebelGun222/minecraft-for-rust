use super::model::{FOV_STEPS, Lang, MENU_SCALES, Options};
use atomic_client::{World, survival_app};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

const MAX_JSON: u64 = 4096;
const MAX_WORLDS: u32 = 4096;

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg)
}

fn read_document(path: &Path) -> io::Result<Option<Value>> {
    match fs::symlink_metadata(path) {
        Ok(meta) if !meta.file_type().is_file() || meta.len() > MAX_JSON => {
            return Err(bad("Not a regular Atomic settings file"));
        }
        Ok(_) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e),
    }
    let mut data = Vec::new();
    File::open(path)?
        .take(MAX_JSON + 1)
        .read_to_end(&mut data)?;
    if data.len() as u64 > MAX_JSON {
        return Err(bad("Atomic settings file is oversized"));
    }
    serde_json::from_slice(&data)
        .map(Some)
        .map_err(|e| bad(&e.to_string()))
}

fn check_shape(v: &Value, keys: &[&str]) -> io::Result<()> {
    if v.as_object()
        .is_some_and(|o| o.len() == keys.len() && keys.iter().all(|k| o.contains_key(*k)))
        && v["version"].as_u64() == Some(1)
    {
        Ok(())
    } else {
        Err(bad("Unknown Atomic file version or keys"))
    }
}

fn write_document(path: &Path, doc: &Value, no_overwrite: bool) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| bad("No parent for the Atomic settings file"))?;
    let mut t = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut t, doc)?;
    t.write_all(b"\n")?;
    t.as_file().sync_all()?;
    if no_overwrite {
        t.persist_noclobber(path)?;
    } else {
        t.persist(path)?;
    }
    Ok(())
}

// Independent from client-options: Title and Pause share one ordered list.
// None means old automatic mode; Some([]) means the user switched off packs.
#[cfg(feature="candidate-pack-stack264")]
fn validate_pack_names(names:&[String])->io::Result<()> {
    use atomic_client::resource_packs::selection264::{MAX_ACTIVE,valid_name};
    let mut seen=std::collections::BTreeSet::new();
    if names.len()>MAX_ACTIVE || !names.iter().all(|n|valid_name(n)&&seen.insert(n)) {
        return Err(bad("Invalid resource pack priority list"));
    }
    Ok(())
}
#[cfg(feature="candidate-pack-stack264")]
pub fn read_pack_order(path:&Path)->io::Result<Option<Vec<String>>> {
    let Some(v)=read_document(path)? else{return Ok(None)};
    check_shape(&v,&["version","topFirst"])?;
    let names:Vec<String>=serde_json::from_value(v["topFirst"].clone()).map_err(|_|bad("Invalid resource pack names"))?;
    validate_pack_names(&names)?;Ok(Some(names))
}
#[cfg(feature="candidate-pack-stack264")]
pub fn write_pack_order(path:&Path,names:&[String])->io::Result<()> {
    let empty=read_pack_order(path)?.is_none();validate_pack_names(names)?;
    write_document(path,&json!({"version":1,"topFirst":names}),empty)
}
pub fn read_options(path: &Path) -> io::Result<Options> {
    let Some(v) = read_document(path)? else {
        return Ok(Options::default());
    };
    // V1 was deliberately strict, and had no bobbing preference. Read it as
    // the previous default (enabled), without rewriting on open. V2 admits
    // exactly one additional, typed field. Unknown/malformed files remain
    // untouched and must not be silently interpreted as a toggle.
    let view_bobbing=match v["version"].as_u64() {
        Some(1)=>{check_shape(&v,&["version","language","fov","menuScale"])?;true},
        Some(2) if v.as_object().is_some_and(|o|o.len()==5 && ["version","language","fov","menuScale","viewBobbing"].iter().all(|k|o.contains_key(*k)))=>
            v["viewBobbing"].as_bool().ok_or_else(||bad("Invalid view bobbing preference"))?,
        Some(3) if cfg!(feature="candidate-menu-slider264") && v["fovControl"]=="integerDegrees"
            && v.as_object().is_some_and(|o|o.len()==6 && ["version","language","fov","menuScale","viewBobbing","fovControl"].iter().all(|k|o.contains_key(*k))) => {
            v["viewBobbing"].as_bool().ok_or_else(||bad("Invalid view bobbing preference"))?
        },
        _=>return Err(bad("Unknown Atomic settings version or keys")),
    };
    let lang = match v["language"].as_str() {
        Some("ru") => Lang::Ru,
        Some("en") => Lang::En,
        _ => return Err(bad("Unknown game language")),
    };
    let checked = |key: &str, values: &[u16]| {
        v[key]
            .as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| values.contains(n))
            .ok_or_else(|| bad("Invalid Atomic display option"))
    };
    Ok(Options {
        lang,
        fov: if v["version"].as_u64()==Some(3) {
            v["fov"].as_u64().filter(|n|(30..=110).contains(n)).ok_or_else(||bad("FOV outside supported range"))? as u16
        }else{checked("fov", &FOV_STEPS)?},
        scale: checked("menuScale", &MENU_SCALES)?,
        view_bobbing,
    })
}
pub fn write_options(path: &Path, value: Options) -> io::Result<()> {
    // Refuse to replace an unreadable or newer settings file even after the
    // app has opened on safe defaults. A world or launcher setting never shares this path.
    read_options(path)?;
    if !(FOV_STEPS.contains(&value.fov) || (cfg!(feature="candidate-menu-slider264") && (30..=110).contains(&value.fov))) || !MENU_SCALES.contains(&value.scale) {
        return Err(bad("Options are out of range"));
    }
    // Integer values beyond the old list require a distinct persisted schema.
    // Once upgraded, retain it on later edits instead of oscillating versions.
    let was_v3=read_document(path)?.is_some_and(|v|v["version"].as_u64()==Some(3));
    let version=if was_v3 || !FOV_STEPS.contains(&value.fov){3}else{2};
    let mut doc=json!({"version":version,"language":value.lang.text("ru","en"),"fov":value.fov,"menuScale":value.scale,"viewBobbing":value.view_bobbing});
    if version==3{doc["fovControl"]=json!("integerDegrees");}
    write_document(path,&doc,false)
}

#[cfg(feature="candidate-world-rows264")]
#[path="world_facts264.rs"] pub mod world_facts;
#[derive(Clone, Debug)]
pub struct NamedWorld {
    #[cfg(feature="candidate-world-rows264")] pub facts:world_facts::Facts,
    pub path: PathBuf,
    pub name: String,
    pub survival: bool,
    /// Named-world metadata is managed; older standalone files are playable but not renamed/deleted.
    pub managed: bool,
}
impl NamedWorld{
    pub fn details(&self,l:Lang)->String{
        let mode=l.text(if self.survival{"Выживание"}else{"Творческий"},if self.survival{"Survival"}else{"Creative"});
        #[cfg(not(feature="candidate-world-rows264"))] {mode.to_owned()}
        #[cfg(feature="candidate-world-rows264")] {
            let f=&self.facts;
            let name_date=f.date.as_ref().map_or_else(||f.folder.clone(),|date|format!("{} ({date})",f.folder));
            let format=f.schema.map_or_else(||l.text("формат неизвестен","format unknown").into(),|v|format!("Atomic v{v}"));
            format!("{name_date}\n{mode} · {format}")
        }
    }
}
pub fn valid_name(name: &str) -> bool {
    let n = name.trim();
    (1..=34).contains(&n.chars().count())
        && n != "."
        && n != ".."
        && n.chars().all(|ch| {
            !ch.is_control()
                && !"/\\:<>|*?\"".contains(ch)
                && !matches!(ch, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
        })
}
fn created(worlds: &Path, create: bool) -> io::Result<Option<PathBuf>> {
    let dir = worlds.join("created");
    let regular = |p: &Path| fs::symlink_metadata(p).map(|meta| meta.file_type().is_dir());
    match regular(&dir) {
        Ok(true) => Ok(Some(dir)),
        Ok(false) => Err(bad("Created-world root is not an ordinary directory")),
        Err(e) if e.kind() == io::ErrorKind::NotFound && create => {
            match fs::create_dir(&dir) {
                Ok(()) => {}
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists && regular(&dir)? => {}
                Err(e) => return Err(e),
            }
            Ok(Some(dir))
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
/// Numeric seeds use every signed bit; text seeds use Java String.hashCode over UTF-16
/// units. This is seed-input compatibility, not a claim that terrain matches Java.
pub fn seed_value(text:&str)->i64 {
    let t=text.trim(); if t.is_empty(){
        use std::hash::{BuildHasher,Hasher};
        return std::collections::hash_map::RandomState::new().build_hasher().finish() as i64
    }
    t.parse().unwrap_or_else(|_|i64::from(t.encode_utf16().fold(0i32,|h,c|h.wrapping_mul(31).wrapping_add(i32::from(c)))))
}
pub fn create_world(worlds: &Path, name: &str, survival: bool) -> io::Result<NamedWorld> {
    create_world_with_seed(worlds,name,survival,seed_value(""))
}
pub fn create_world_with_seed(worlds: &Path, name: &str, survival: bool, seed:i64) -> io::Result<NamedWorld> {
    if !valid_name(name) {
        return Err(bad("Invalid world name"));
    }
    let name = name.trim().to_owned();
    let dir = created(worlds, true)?.ok_or_else(|| bad("Could not create world folder"))?;
    for id in 1..=MAX_WORLDS {
        let p = dir.join(format!("world-{id:04}"));
        match fs::create_dir(&p) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
        let path = p.join("world.json");
        // The metadata is the publication marker. An interrupted or failed write
        // leaves an untouched, non-selectable directory, never a partial list entry.
        if survival {
            survival_app::write_exploration_world(&path,seed)
        } else {
            World::create_exploration(&path,seed)
        }
        .map_err(|e| io::Error::other(e.to_string()))?;
        write_document(
            &p.join("meta.json"),
            &json!({"version":1,"name":name,"mode":if survival {"survival"}else{"creative"}}),
            true,
        )?;
        return Ok(NamedWorld {
            path,
            name,
            survival,
            managed:true,
            #[cfg(feature="candidate-world-rows264")] facts:Default::default(),
        });
    }
    Err(io::Error::other("No free Atomic world ID"))
}
pub fn list_worlds(worlds: &Path) -> io::Result<Vec<NamedWorld>> {
    let Some(dir) = created(worlds, false)? else {
        return Ok(vec![]);
    };
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let file_name = entry.file_name();
        let id = file_name
            .to_str()
            .and_then(|n| n.strip_prefix("world-"))
            .filter(|n| n.len() == 4 && n.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|n| n.parse::<u32>().ok());
        if !id.is_some_and(|id| (1..=MAX_WORLDS).contains(&id)) {
            continue;
        }
        let p = entry.path();
        let file = p.join("world.json");
        if !fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_file()) {
            continue;
        }
        let Ok(Some(v)) = read_document(&p.join("meta.json")) else {
            continue;
        };
        if check_shape(&v, &["version", "name", "mode"]).is_err() {
            continue;
        }
        let Some(name) = v["name"].as_str().filter(|n| valid_name(n)) else {
            continue;
        };
        let survival = match v["mode"].as_str() {
            Some("survival") => true,
            Some("creative") => false,
            _ => continue,
        };
        found.push(NamedWorld {
            path: file,
            name: name.to_owned(),
            survival,
            managed:true,
            #[cfg(feature="candidate-world-rows264")] facts:Default::default(),
        });
    }
    found.sort_by(|a, b| b.path.cmp(&a.path));
    Ok(found)
}

/// Production Singleplayer lists actually present saves, including explicitly
/// identified historical standalone files. It does not manufacture templates.
pub fn playable_worlds(worlds:&Path)->io::Result<Vec<NamedWorld>>{
    let mut found=list_worlds(worlds)?;
    for (filename,survival,name) in [("default.json",false,"Legacy Creative"),("survival.json",true,"Legacy Survival")]{
        let path=worlds.join(filename);
        if !fs::symlink_metadata(&path).is_ok_and(|m|m.file_type().is_file()&&m.len()<=4*1024*1024){continue}
        let mut bytes=Vec::new();
        if File::open(&path).and_then(|f|f.take(4*1024*1024+1).read_to_end(&mut bytes)).is_err(){continue}
        let Ok(v)=serde_json::from_slice::<Value>(&bytes)else{continue};
        let doc=if survival{&v["world"]}else{&v};
        if doc["version"].as_u64().is_none()||!doc["blocks"].is_array()||survival&&!v["slots"].is_array(){continue}
        found.push(NamedWorld{path,name:name.into(),survival,managed:false,
          #[cfg(feature="candidate-world-rows264")] facts:Default::default()});
    }
    #[cfg(feature="candidate-world-rows264")] {
        for w in &mut found{w.facts=world_facts::Facts::read(&w.path,w.managed);}
        found.sort_by(|a,b| b.facts.modified.cmp(&a.facts.modified).then_with(||a.path.cmp(&b.path)));
    }
    Ok(found)
}
/// Revalidate selected identity against a fresh regular directory/meta
/// traversal. A corrupted, replaced, or legacy world cannot be edited.
fn checked_selected(worlds:&Path,selected:&NamedWorld)->io::Result<PathBuf>{
    if !selected.managed{return Err(bad("Legacy world is not managed"))}
    if !fs::symlink_metadata(worlds)?.file_type().is_dir(){return Err(bad("World root is not ordinary"))}
    let current=list_worlds(worlds)?.into_iter().find(|w|w.path==selected.path)
        .ok_or_else(||bad("Selected world no longer exists"))?;
    if current.name!=selected.name||current.survival!=selected.survival{return Err(bad("Selected world identity changed"))}
    current.path.parent().map(Path::to_path_buf).ok_or_else(||bad("No world directory"))
}
/// Reject changed metadata, linked world paths and linked lock files before
/// acquiring the ordinary world lock. Re-create additionally validates again
/// after the lock has been acquired.
pub fn check_recreate_target(worlds:&Path,selected:&NamedWorld)->io::Result<()>{
    checked_selected(worlds,selected)?;
    let lock=selected.path.with_extension("lock");
    match fs::symlink_metadata(lock){
        Ok(m) if m.file_type().is_file()=>Ok(()),
        Ok(_)=>Err(bad("Not an ordinary world lock")),
        Err(e) if e.kind()==io::ErrorKind::NotFound=>Ok(()),
        Err(e)=>Err(e),
    }
}
#[derive(Clone,Debug,PartialEq,Eq)]
pub struct RecreateOptions {pub name:String,pub survival:bool,pub seed:i64}
/// Re-create imports only validated creation settings, never gameplay state.
/// The caller snapshots this once when a world is selected and revalidates
/// under its existing world lock on the explicit Re-create action.
pub fn recreate_options(worlds:&Path,selected:&NamedWorld,lang:Lang)->io::Result<RecreateOptions>{
    let dir=checked_selected(worlds,selected)?;
    let seed=World::verified_recreate_seed(&dir.join("world.json"),selected.survival)
        .map_err(|e|bad(&e.to_string()))?;
    let suffix=lang.text(" — копия"," - Copy");
    let prefix:String=selected.name.trim().chars().take(34-suffix.chars().count()).collect();
    let name=format!("{}{suffix}",prefix.trim_end());
    if !valid_name(&name){return Err(bad("Invalid copied world name"))}
    Ok(RecreateOptions{name,survival:selected.survival,seed})
}
pub fn rename_world(worlds:&Path,selected:&NamedWorld,name:&str)->io::Result<()>{
    if !valid_name(name){return Err(bad("Invalid world name"))}
    let dir=checked_selected(worlds,selected)?;
    write_document(&dir.join("meta.json"),&json!({"version":1,"name":name.trim(),"mode":if selected.survival{"survival"}else{"creative"}}),false)
}
/// Reversible logical deletion: quarantine ONLY the selected world's
/// publication metadata. Existing world.json and all backups stay byte-for-byte
/// unchanged. Save directory remains reserved from future allocation.
pub fn retire_world(worlds:&Path,selected:&NamedWorld)->io::Result<()>{
    let dir=checked_selected(worlds,selected)?;
    let meta=dir.join("meta.json");
    let retired=dir.join("retired-meta.json");
    let doc=read_document(&meta)?.ok_or_else(||bad("Missing selected world metadata"))?;
    match read_document(&retired)?{
        Some(existing) if existing==doc=>{},
        Some(_)=>return Err(bad("Retired-world marker already belongs to another identity")),
        None=>write_document(&retired,&doc,true)?,
    }
    if read_document(&meta)?.as_ref()!=Some(&doc){return Err(bad("Selected metadata changed"))}
    fs::remove_file(meta)
}

pub fn append_name_batch(name: &mut String, popped: impl Iterator<Item = char>) {
    let frame: Vec<_> = popped.collect();
    for c in frame.into_iter().rev() {
        if name.chars().count() >= 34 || c.is_control() {
            continue;
        }
        let mut candidate = name.clone();
        candidate.push(c);
        if valid_name(&candidate) || c == ' ' && !name.is_empty() {
            *name = candidate;
        }
    }
}

//! Local resource selection for the independent, optional pack-stack candidate.
//! No path from metadata is followed. Only the already-supported renderer keys
//! are read; pack models, shaders, audio and executable files are not inputs.
use super::*;
use std::collections::{BTreeMap,HashSet};
pub const MAX_ACTIVE:usize=8;
const STACK_READ_LIMIT:u64=128*1024*1024;
#[derive(Clone,Debug,Eq,PartialEq)]
pub struct Entry{pub name:String,pub folder:bool}
fn invalid()->io::Error{io::Error::other("Invalid local resource pack selection")}
pub fn valid_name(name:&str)->bool{
 !name.is_empty()&&name.len()<=255&&!name.starts_with('.')&&!name.ends_with(['.',' '])&&
 !name.chars().any(|c|c.is_control()||matches!(c,'/'|'\\'|':'|'*'|'?'|'"'|'<'|'>'|'|'))&&
 Path::new(name).components().count()==1&&Path::new(name).file_name().is_some_and(|s|s==name)
}
pub fn discover(root:&Path)->io::Result<Vec<Entry>>{
 if !ordinary_directory(root){return Err(invalid())}
 let mut list=Vec::new();
 for(i,e)in fs::read_dir(root)?.enumerate(){
  if i>=MAX_DIRECTORY_ENTRIES{return Err(invalid())}
  let e=e?;let Some(name)=e.file_name().to_str().map(str::to_owned)else{continue};if !valid_name(&name){continue}
  let m=fs::symlink_metadata(e.path())?;if is_reparse(&m){continue}
  let folder=m.is_dir();
  if folder{
   if !fs::symlink_metadata(e.path().join("pack.mcmeta")).is_ok_and(|v|v.is_file()&&!is_reparse(&v)&&v.len()<=MAX_METADATA){continue;}
  }else if !(m.is_file()&&m.len()<=MAX_ARCHIVE_BYTES&&Path::new(&name).extension().is_some_and(|v|v.eq_ignore_ascii_case("zip"))){continue;}
  list.push(Entry{name,folder});
 }
 list.sort_by(|a,b|a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(||a.name.cmp(&b.name)));
 Ok(list)
}
fn dir_member(root:&Path,name:&str,cap:u64,budget:&mut u64)->io::Result<Option<Vec<u8>>>{
 let mut p=root.to_owned();let mut iter=name.split('/').peekable();
 while let Some(c)=iter.next(){
  if !valid_name(c){return Err(invalid())}p.push(c);
  let meta=match fs::symlink_metadata(&p){Ok(m)=>m,Err(e)if e.kind()==io::ErrorKind::NotFound=>return Ok(None),Err(e)=>return Err(e)};
  if is_reparse(&meta){return Err(invalid())}
  if iter.peek().is_some(){if !meta.is_dir(){return Err(invalid())}}
  else{
   if !meta.is_file() || meta.len()>cap || meta.len()>*budget{return Err(invalid())}
   let bytes=read_bounded(ordinary_file(&p,cap)?,cap)?;
   *budget=budget.checked_sub(bytes.len() as u64).ok_or_else(invalid)?;return Ok(Some(bytes))
  }
 }Err(invalid())
}
pub fn selected(root:&Path,ordered:&[String])->io::Result<LocalPack>{
 if ordered.len()>MAX_ACTIVE{return Err(invalid())}
 let mut unique=HashSet::new();
 if !ordered.iter().all(|n|valid_name(n)&&unique.insert(n)){return Err(invalid())}
 if ordered.is_empty(){return Ok(LocalPack::default())}
 let available:BTreeMap<_,_>=discover(root)?.into_iter().map(|e|(e.name.clone(),e)).collect();
 let mut out=LocalPack::default();let mut budget=STACK_READ_LIMIT;
 // Highest priority is first. Insert each PNG only where a higher pack did
 // not already provide one. A missing PNG uses the next pack, not a blank.
 for name in ordered{
  let info=available.get(name).ok_or_else(invalid)?;let path=root.join(name);
  let scanned=if info.folder{
   if !ordinary_directory(&path){return Err(invalid())}
   load_texture_members(|member,cap|dir_member(&path,member,cap,&mut budget))
  }else{
   let m=fs::symlink_metadata(&path)?;if is_reparse(&m)||!m.is_file(){return Err(invalid())}
   budget=budget.checked_sub(m.len()).ok_or_else(invalid)?;open(&path)
  }.map_err(|why|io::Error::other(format!("{name}: {why:?}")))?;
  for(k,v)in scanned.images{out.images.entry(k).or_insert(v);}
  for(k,v)in scanned.shared{out.shared.entry(k).or_insert(v);}
  out.rejected=out.rejected.saturating_add(scanned.rejected);
 }
 out.name=Some(ordered.join(" + "));out.status=if out.loaded()==Key::SUPPORTED_FROM_PACK.len(){PackStatus::Active}else{PackStatus::Partial};Ok(out)
}

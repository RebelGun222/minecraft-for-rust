//! Metadata for Atomic's own save list. Opens files read-only, samples one small
//! JSON prefix per rescan (never per rendered frame), and never imports Java saves.
use std::{fmt,fs,io::{BufReader,Read},path::Path,time::{SystemTime,UNIX_EPOCH}};
use serde::{de::{IgnoredAny,MapAccess,Visitor},Deserializer};
#[derive(Clone,Debug,Default)]
pub struct Facts{pub modified:Option<SystemTime>,pub date:Option<String>,pub schema:Option<u16>,pub folder:String}
const HEADER:u64=8192;
struct RootVersion<'a>(&'a std::cell::Cell<Option<u16>>);
impl<'de> Visitor<'de> for RootVersion<'_>{
    type Value=();
    fn expecting(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{f.write_str("Atomic save header")}
    fn visit_map<A:MapAccess<'de>>(self,mut map:A)->Result<Self::Value,A::Error>{
        while let Some(k)=map.next_key::<String>()?{
            if k=="version"{
                self.0.set(Some(map.next_value::<u16>()?));
                // Stop intentionally at the header; deserialize_map would otherwise
                // require and traverse the entire document to find its closing brace.
                return Err(serde::de::Error::custom("end of Atomic summary prefix"));
            }
            map.next_value::<IgnoredAny>()?;
        }Ok(())
    }
}
fn local_date(time:SystemTime)->Option<String>{
    let seconds=match time.duration_since(UNIX_EPOCH){Ok(d)=>i64::try_from(d.as_secs()).ok()?,
        Err(e)=>{let d=e.duration();i64::try_from(d.as_secs()).ok()?.checked_add(i64::from(d.subsec_nanos()!=0))?.checked_neg()?}};
    let ts=libc::time_t::try_from(seconds).ok()?;let mut parts=std::mem::MaybeUninit::<libc::tm>::uninit();
    // The re-entrant C call writes into caller-owned storage. On failure it is
    // never read; unlike localtime(), no shared result survives a thread switch.
    #[cfg(unix)] let ok=unsafe{!libc::localtime_r(&ts,parts.as_mut_ptr()).is_null()};
    #[cfg(windows)] let ok=unsafe{libc::localtime_s(parts.as_mut_ptr(),&ts)==0};
    #[cfg(not(any(windows,unix)))] let ok=false;
    if !ok{return None}
    let parts=unsafe{parts.assume_init()};let year=parts.tm_year.checked_add(1900)?;
    if !(1..=9999).contains(&year){return None}
    Some(format!("{:02}/{:02}/{:04}, {:02}:{:02}",parts.tm_mday,parts.tm_mon+1,year,parts.tm_hour,parts.tm_min))
}
impl Facts{
    pub fn read(path:&Path,managed:bool)->Self{
        let folder=if managed{path.parent().and_then(Path::file_name)}else{path.file_name()};
        let mut f=Self{folder:folder.and_then(|s|s.to_str()).unwrap_or_default().into(),..Self::default()};
        let Ok(meta)=fs::symlink_metadata(path)else{return f};if !meta.is_file()||meta.file_type().is_symlink(){return f}
        f.modified=meta.modified().ok();f.date=f.modified.and_then(local_date);
        let Ok(file)=fs::File::open(path)else{return f};
        let mut d=serde_json::Deserializer::from_reader(BufReader::new(file.take(HEADER)));
        // Header only, not a save validity/compatibility check. Actual load still
        // does full structural and format validation under the existing world lock.
        let slot=std::cell::Cell::new(None);let _=d.deserialize_map(RootVersion(&slot));f.schema=slot.get();f
    }
}

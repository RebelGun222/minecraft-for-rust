//! V2-only player hotbar persistence. Contract adapted from MIT VoxelCraft
//! 4ac206015d13bf7475ecbd3648a648ca767d7bae, persistence.rs:448-478,
//! 543-585 (authoritative saved selected/slots) and app.rs:282-298,
//! 2649-2664 (save real session inventory; load at world opening).
//! Atomic keeps its own versioned JSON, validates rather than clamps bad input,
//! and never changes legacy worlds or a previous rejected save.
use serde::{Deserialize,Serialize};
use crate::{Failure,Material,creative_palette::Selection,shared_cubes::CubeRegistry};

pub(crate) const COUNT:usize=9;

/// Missing field is an old save/default. An explicitly malformed null is
/// not an absent field and must not silently cause destructive fallback.
pub(crate) fn nonnull_optional<'de,D,T>(d:D)->Result<Option<T>,D::Error>
where D:serde::Deserializer<'de>,T:Deserialize<'de> {
    T::deserialize(d).map(Some)
}

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CreativeHotbar {
    pub(crate) selected:u8,
    pub(crate) slots:[Option<String>;COUNT],
}

pub(crate) fn legacy_id(m:Material)->Option<&'static str>{
    // Real supported default Creative choices, not display names.
    Material::ALL.contains(&m).then(||m.java_block_id())
}
pub(crate) fn selection_id(s:Selection)->Option<&'static str>{
    match s {
        Selection::Legacy(m)=>legacy_id(m),
        Selection::Shared(c)=>Some(c.java_key()),
    }
}
fn restore_id(id:&str)->Option<Selection>{
    if let Some(m)=Material::ALL.iter().copied().find(|&m|legacy_id(m)==Some(id)){
        return Some(Selection::Legacy(m))
    }
    CubeRegistry::embedded().by_java(id).map(Selection::Shared)
}
impl CreativeHotbar {
    pub(crate) fn capture(slots:&[Option<Selection>;COUNT],selected:usize)->Result<Self,Failure>{
        if selected>=COUNT{return Err("Selected Creative hotbar slot out of range".into())}
        let mut out=Self{selected:selected as u8,slots:std::array::from_fn(|_|None)};
        for (i,slot) in slots.iter().enumerate(){
            if let Some(choice)=slot {
                out.slots[i]=Some(selection_id(*choice).ok_or("Unknown Creative hotbar choice")?.to_owned());
            }
        }
        out.restore()?;
        Ok(out)
    }
    pub(crate) fn restore(&self)->Result<([Option<Selection>;COUNT],usize),Failure>{
        if usize::from(self.selected)>=COUNT{return Err("Selected Creative hotbar slot out of range".into())}
        let mut slots=[None;COUNT];
        for (i,id) in self.slots.iter().enumerate(){
            if let Some(id)=id {
                slots[i]=Some(restore_id(id).ok_or("Unknown Creative hotbar registry ID")?);
            }
        }
        // A repeated item in distinct slots is valid user behavior. Fixed
        // length positional array makes duplicate slot *indices* impossible.
        Ok((slots,usize::from(self.selected)))
    }
    pub(crate) fn defaults()->Self {
        Self::capture(&std::array::from_fn(|i|Material::ALL.get(i).copied().map(Selection::Legacy)),0)
            .expect("known default Creative choices")
    }
}

/// Read-only post-present witness of the very slots and label supplied to
/// the native hotbar renderer. No controls or state injection.
pub(crate) fn publish(previous:&mut Option<serde_json::Value>,frame:serde_json::Value) {
    if previous.as_ref()==Some(&frame){return}
    eprintln!("Atomic hotbar state: {frame}");
    *previous=Some(frame);
}

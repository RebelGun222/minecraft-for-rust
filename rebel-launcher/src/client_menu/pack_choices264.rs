//! Candidate resource-screen state, independent of graphics and the filesystem.
//! The displayed indexes always point into a complete, unfiltered list.
use atomic_client::resource_packs::selection264::MAX_ACTIVE;
pub const VISIBLE:usize=5;
#[derive(Clone,Debug)]
pub struct Choices {
 pub available:Vec<String>,pub chosen:Vec<String>,pub query:String,pub offsets:[usize;2],
 pub picked:Option<(usize,String)>,
}
impl Choices{
 pub fn new(available:Vec<String>,chosen:Vec<String>)->Self{Self{available,chosen,query:String::new(),offsets:[0,0],picked:None}}
 pub fn name(&self,side:usize,id:usize)->Option<&str>{
   match side{0=>self.available.get(id),1=>self.chosen.get(id),_=>None}.map(String::as_str)
 }
 pub fn matching(&self,side:usize)->Vec<usize>{
   let q=self.query.trim().to_lowercase();
   let source=if side==1{&self.chosen}else{&self.available};
   source.iter().enumerate().filter(|(_,name)|
     (side==1||!self.chosen.contains(name)) && (q.is_empty()||name.to_lowercase().contains(&q))
   ).map(|(i,_)|i).collect()
 }
 pub fn visible(&self,side:usize)->Vec<usize>{
   let all=self.matching(side);let offset=self.offsets[side].min(all.len().saturating_sub(VISIBLE));
   all.into_iter().skip(offset).take(VISIBLE).collect()
 }
 pub fn scroll(&mut self,side:usize,steps:isize){
   let max=self.matching(side).len().saturating_sub(VISIBLE);
   self.offsets[side]=self.offsets[side].min(max).saturating_add_signed(steps).min(max);
 }
 pub fn op(&mut self,side:usize,id:usize,which:i8)->bool{
  let Some(name)=self.name(side,id).map(str::to_owned) else{return false};
  let next=match (side,which){
   (0,0) if self.chosen.len()<MAX_ACTIVE&&!self.chosen.contains(&name)=>{self.chosen.insert(0,name.clone());1},
   (1,0)=>{self.chosen.remove(id);0},
   (1,-1)if id>0=>{self.chosen.swap(id,id-1);1},
   (1,1)if id+1<self.chosen.len()=>{self.chosen.swap(id,id+1);1}, _=>return false
  };
  self.picked=Some((next,name.clone()));
  for s in 0..2{self.scroll(s,0);}
  if let Some(pos)=self.matching(next).iter().position(|&i|self.name(next,i)==Some(name.as_str())){
     if pos<self.offsets[next]{self.offsets[next]=pos}
     if pos>=self.offsets[next]+VISIBLE{self.offsets[next]=pos+1-VISIBLE}
  }
  true
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn transfer_priority_and_filtered_reorder_use_absolute_indices(){
  let mut c=Choices::new(["Amber","Blue","Cobalt"].map(str::to_owned).to_vec(),vec![]);
  c.query="bl".into();assert_eq!(c.visible(0),[1]);assert!(c.op(0,1,0));
  c.query.clear();assert!(c.op(0,2,0));assert_eq!(c.chosen,["Cobalt","Blue"]);c.query="BLUE".into();assert_eq!(c.visible(1),[1]);assert!(c.op(1,1,-1));assert_eq!(c.chosen,["Blue","Cobalt"]);
  assert!(!c.op(1,0,-1));assert!(c.op(1,0,0));assert_eq!(c.visible(0),[1]);
 }
 #[test]fn scroll_limits_maximum_and_missing_selected_entry_can_be_removed(){
  let mut c=Choices::new((0..14).map(|i|format!("pack {i:02}")).collect(),vec!["no longer installed".into()]);
  c.scroll(0,99);assert_eq!(c.visible(0),[9,10,11,12,13]);c.scroll(0,-99);
  for i in 0..7{assert!(c.op(0,i,0))}assert!(!c.op(0,7,0));assert!(c.op(1,7,0));
  assert!(c.op(0,7,0));assert_eq!(c.chosen.len(),MAX_ACTIVE);
 }
}

use serde_json::Value;
use crate::{inventory::Stack,item::Item};
use std::collections::{BTreeMap,BTreeSet};
#[path="../../voxelcraft/src/loot_data/table.rs"] pub mod table;
thread_local!{static NAMES:std::cell::RefCell<Vec<String>>=const{std::cell::RefCell::new(Vec::new())};}
pub fn set_names(names:Vec<String>){NAMES.with(|n|*n.borrow_mut()=names);}
pub fn item_of(name:&str)->Option<Item>{NAMES.with(|n|n.borrow().iter().position(|v|v==name).map(|i|Item(i as u16)))}
pub fn full_id(id:&str)->String{if id.contains(':'){id.into()}else{format!("minecraft:{id}")}}
pub fn short_id(id:&str)->&str{id.strip_prefix("minecraft:").unwrap_or(id)}
pub fn field<'a>(v:&'a Value,k:&str)->Result<&'a Value,String>{v.get(k).ok_or_else(||format!("missing {k}"))}
pub fn string<'a>(v:&'a Value,k:&str)->Result<&'a str,String>{field(v,k)?.as_str().ok_or_else(||format!("invalid {k}"))}
pub fn opt_bool(v:&Value,k:&str,d:bool)->Result<bool,String>{v.get(k).map_or(Ok(d),|x|x.as_bool().ok_or("bad bool".into()))}
#[derive(Clone,Debug,PartialEq)] pub struct Condition;
impl Condition{pub fn parse(_:&Value)->Result<Self,String>{Err("conditions not tested".into())}pub fn test(&self,_:&mut Ctx)->bool{panic!("condition invoked")}}
#[derive(Clone,Debug,PartialEq)] pub struct Function;
impl Function{pub fn parse(_:&Value)->Result<Self,String>{Err("modifiers not tested".into())}pub fn apply(&self,_:Option<Stack>,_:&mut Ctx)->Option<Stack>{panic!("modifier invoked")}}
#[derive(Clone,Debug,PartialEq)] pub enum Ids{List(Vec<String>),Tag(String)}
impl Ids{pub fn parse(_:&Value)->Result<Self,String>{Err("tags not tested".into())}}
#[derive(Clone,Debug,PartialEq)] pub struct HolderSet<T>(Vec<T>);
impl<T> HolderSet<T>{
 pub fn parse(_:&Value,_:impl Fn(&Value)->Result<T,String>)->Result<Self,String>{Err("references not tested".into())}
 pub fn resolve(&self,_:Option<&Registries>)->Option<&[T]>{panic!("reference invoked")}
}
pub mod slot{
 use super::*;
 #[derive(Clone,Debug,PartialEq)]pub struct SlotSource;
 impl SlotSource{pub fn parse(_:&Value)->Result<Self,String>{Err("slots not tested".into())}pub fn copies(&self,_:&mut Ctx)->Vec<Option<Stack>>{panic!("slot invoked")}}
}
pub mod builtin{
 use super::table::Table;
 pub fn table(_:&str)->Option<&'static Table>{panic!("builtin invoked")}
 pub fn referenced(_:&str)->Option<&'static Table>{panic!("reference invoked")}
}
pub mod number{
 use super::*;
 #[derive(Clone,Debug,PartialEq)]pub enum Int{Constant(i32)}
 #[derive(Clone,Debug,PartialEq)]pub enum Float{Constant(f32)}
 impl Int{pub fn parse(v:&Value)->Result<Self,String>{v.as_i64().and_then(|n|i32::try_from(n).ok()).map(Self::Constant).ok_or("nonconstant provider refused".into())}pub fn get(&self,_:&mut Ctx)->i32{let Self::Constant(n)=self;*n}}
 impl Float{pub fn parse(v:&Value)->Result<Self,String>{v.as_f64().map(|n|Self::Constant(n as f32)).ok_or("nonconstant provider refused".into())}pub fn get(&self,_:&mut Ctx)->f32{let Self::Constant(n)=self;*n}}
 pub fn kind(v:&Value)->Result<&str,String>{Ok(short_id(string(v,"type")?))}
}
pub struct Registries{pub removed_tables:BTreeSet<String>,pub loot_tables:BTreeMap<String,Box<table::Table>>}
pub struct Rng{draws:Vec<u32>,pub index:usize}
impl Rng{pub fn bounded(&mut self,n:u32)->u32{let v=self.draws[self.index];self.index+=1;assert!(v<n);v}}
pub struct Ctx<'a>{pub luck:f32,pub rng:Rng,pub registries:Option<&'a Registries>,budget:usize,exhausted:bool}
impl Ctx<'_>{
 pub fn new(draws:Vec<u32>)->Self{Self{luck:0.,rng:Rng{draws,index:0},registries:None,budget:100000,exhausted:false}}
 pub fn spend(&mut self,n:usize)->bool{if n>self.budget{self.exhausted=true;false}else{self.budget-=n;true}}
 pub fn exhausted(&self)->bool{self.exhausted}
 pub fn push_reward(&mut self,out:&mut Vec<Stack>,s:Stack){out.push(s)}
}

// Isolated host for the unmodified VoxelCraft table.rs only. All untested
// systems reject or panic if used; no donor assets, game, or fake condition results.
extern crate self as log;
#[macro_export] macro_rules! warn { ($($arg:tt)*) => { eprintln!($($arg)*); } }
use serde_json::Value;
use std::io::Read;
mod item {
    #[derive(Debug,Clone,Copy,PartialEq,Eq)]
    pub struct Item(pub u16);
    impl Item {pub const STICK: Self=Self(u16::MAX);}
}
mod inventory {
    #[derive(Debug,Clone,Copy)]
    pub struct Stack {pub item:crate::item::Item,pub count:u8}
    impl Stack {pub fn new(item:crate::item::Item,count:u8)->Self{Self{item,count}}}
}
mod commands {pub mod tags {pub fn values(_: &str,_:&str)->Vec<String>{panic!("tags unsupported")}}}
#[path="host.rs"] mod loot_data;
fn main(){
    let mut input=String::new();
    std::io::stdin().read_to_string(&mut input).unwrap();
    let rows: Vec<Value>=serde_json::from_str(&input).unwrap();
    let mut results=vec![];
    for row in rows {
        let names:Vec<String>=serde_json::from_value(row["names"].clone()).unwrap();
        let draws:Vec<u32>=serde_json::from_value(row["draws"].clone()).unwrap();
        loot_data::set_names(names.clone());
        let table=loot_data::table::Table::parse(&row["table"]).unwrap();
        let mut ctx=loot_data::Ctx::new(draws);
        let got:Vec<String>=table.roll(&mut ctx).iter().flat_map(|x|std::iter::repeat_n(names[x.item.0 as usize].clone(),x.count as usize)).collect();
        results.push(serde_json::json!({"items":got,"draws_used":ctx.rng.index}));
    }
    println!("{}",serde_json::to_string(&results).unwrap());
}

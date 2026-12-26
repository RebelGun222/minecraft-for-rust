//! Plain 26.4 food properties and licensed item-use lifecycle, scoped to
//! existing seeded Survival vitals and a single ordinary owned hotbar stack.
use super::{Survival, Stack};
use crate::{catalog::{catalog, Item}, Cell, World, BlockAt};
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

#[path="../../third_party/horizon-vitals/item_use_lifecycle.rs"]
#[allow(dead_code)]
mod lifecycle;
use lifecycle::{UseLifecycleWorld,UseState};

#[derive(Debug, Clone, Copy)]
struct Food {
    nutrition:i32, saturation:f32, ticks:i32, limit:u8, remainder:Option<Item>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FoodProjection {
    version:String, source_sha256:String, rows:Vec<(String,i32,f32,f32,u8,Option<String>)>,
}
fn foods()->&'static HashMap<Item,Food> {
    static FOOD:OnceLock<HashMap<Item,Food>>=OnceLock::new();
    FOOD.get_or_init(||{
        let data:FoodProjection=serde_json::from_slice(include_bytes!("../assets/food-use-26.4.json")).expect("26.4 component projection");
        assert_eq!(data.version,"26.4");
        assert_eq!(data.source_sha256,"71396de279ed78699bbbcc41483ae9aadefc3e0cad607666ce96fdd7dafc74e3");
        let mut rows=HashMap::new();
        for (key,nutrition,saturation,seconds,limit,remainder) in data.rows {
            let item=catalog().item_from_java(&key).expect("food registry identity");
            assert_eq!(catalog().item(item).stack_limit,limit);
            let remainder=remainder.map(|s|catalog().item_from_java(&s).expect("registered food remainder"));
            assert!(remainder.is_none() || limit==1);
            // Horizon item_use_catalog.rs, also final Consumable::ticks.
            let ticks=(seconds*20.) as i32;
            assert!(ticks>0 && nutrition>0 && saturation.is_finite() && saturation>=0.);
            assert!(rows.insert(item,Food{nutrition,saturation,ticks,limit,remainder}).is_none());
        }
        assert_eq!(rows.len(),30);
        rows
    })
}
fn facts(item:Item)->Option<Food>{foods().get(&item).copied()}

// Only the instant mushroom family admitted by the exact existing loot and
// harvest facts. Native identities are mapped to registered states, NOT
// chosen yield; existing verified loot returns the actual drop.
pub(super) fn mushroom_key(at:BlockAt)->Option<&'static str>{
    use atomic_voxelgen::block as b;
    match at {
        BlockAt::Native(b::RED_MUSHROOM,0)=>Some("minecraft:red_mushroom"),
        BlockAt::Native(b::BROWN_MUSHROOM,0)=>Some("minecraft:brown_mushroom"),
        _=>None,
    }
}
pub(super) fn harvest_mushroom(world:&World,cell:Cell,held:Option<Stack>)
    ->Result<Option<(Item,u8)>,String>
{
    use crate::{loot264::HarvestEligibility,loot_program264::PlainTool};
    let key=world.block_at(cell).and_then(mushroom_key).ok_or("missing mushroom")?;
    if !crate::harvest264::is_instant_block(key){return Err("unconfirmed instant harvest".into());}
    match crate::ordinary_loot264::plain_tool(held) {
        PlainTool::BareHand=>{},
        PlainTool::PlainItem(key) if crate::harvest264::plain_non_tool(key)=>{},
        _=>return Err("Harvest mushrooms with an empty hand or plain non-tool item".into()),
    }
    let id=crate::registry264::registry().state_id(key,&[]).ok_or("unregistered mushroom state")?;
    crate::ordinary_loot264::resolve_registered_state(id,held,HarvestEligibility::ConfirmedEligible,&mut None)
}

#[derive(Clone,Copy,Debug,PartialEq)]
pub(crate) enum FoodUseResult {
    Idle, Full, Cancelled,
    Eating{item:Item,remaining:i32,total:i32},
    Eaten{item:Item,remainder:Option<Item>},
}
impl FoodUseResult {
    pub(crate) fn handled(self)->bool{!matches!(self,Self::Idle|Self::Cancelled)}
}

/// The pending use clock is deliberately transient, just like mining work.
/// Save/reopen cannot complete a held button from the previous session.
#[derive(Default)]
pub(crate) struct FoodUse { active:Option<(usize,UseState<Option<Stack>>)> }
impl FoodUse {
    pub(crate) fn cancel(&mut self){self.active=None;}
    pub(crate) fn advance(&mut self,state:&mut Survival,slot:usize,enabled:bool,
        pressed:bool,held:bool,ticks:u16)->FoodUseResult {
        let stack=state.slots.get(slot).copied().flatten();
        let old=self.active.take();
        let Some(view)=state.vitals() else {return FoodUseResult::Idle};
        if !enabled || !held || view.health<=0. {
            return if old.is_some(){FoodUseResult::Cancelled}else{FoodUseResult::Idle};
        }
        if let Some((old_slot,use_state))=old {
            if old_slot!=slot || stack!=use_state.item {
                return FoodUseResult::Cancelled;
            }
            let item=stack.expect("active food").item;
            let food=facts(item).expect("admitted food");
            let mut use_state=use_state;
            let mut adapter=Host{state,slot,using:true,eaten:None};
            for _ in 0..ticks {
                if !adapter.using {break;}
                lifecycle::tick(&mut adapter,&mut use_state).expect("validated ordinary food lifecycle");
            }
            if let Some(result)=adapter.eaten{return result;}
            self.active=Some((slot,use_state));
            return FoodUseResult::Eating{item,remaining:use_state.remaining,total:food.ticks};
        }
        if !pressed{return FoodUseResult::Idle;}
        let Some(stack)=stack else{return FoodUseResult::Idle;};
        let Some(food)=facts(stack.item) else{return FoodUseResult::Idle;};
        if view.food>=20 {return FoodUseResult::Full;}
        if stack.wear!=0 || stack.count==0 || stack.count>food.limit{return FoodUseResult::Idle;}
        // Start does not retroactively credit ticks from before the press.
        let use_state=UseState{item:Some(stack),remaining:food.ticks,has_recent_kinetic_enemies:false};
        self.active=Some((slot,use_state));
        FoodUseResult::Eating{item:stack.item,remaining:food.ticks,total:food.ticks}
    }
}
struct Host<'a>{
    state:&'a mut Survival,slot:usize,using:bool,eaten:Option<FoodUseResult>,
}
type S=UseState<Option<Stack>>;
impl UseLifecycleWorld for Host<'_> {
    type Error=std::convert::Infallible;
    type Item=Option<Stack>;
    type Hand=usize;
    type Level=();
    fn empty_item(&self)->Self::Item{None}
    fn is_empty(&self,item:Self::Item)->bool{item.is_none()}
    fn same_item_type(&self,a:Self::Item,b:Self::Item)->bool{a.map(|s|s.item)==b.map(|s|s.item)}
    fn using_item(&mut self,_:&mut S)->Result<bool,Self::Error>{Ok(self.using)}
    fn used_hand(&mut self,_:&mut S)->Result<usize,Self::Error>{Ok(self.slot)}
    fn hand_item(&mut self,_:&mut S,slot:usize)->Result<Self::Item,Self::Error>{Ok(self.state.slots[slot])}
    fn set_hand_item(&mut self,_:&mut S,slot:usize,item:Self::Item)->Result<(),Self::Error>{self.state.slots[slot]=item;Ok(())}
    fn level(&mut self,_:&mut S)->Result<(),Self::Error>{Ok(())}
    fn is_client(&mut self,_:&mut S,_:())->Result<bool,Self::Error>{Ok(false)}
    fn remaining_ticks(&mut self,s:&mut S)->Result<i32,Self::Error>{Ok(s.remaining)}
    fn item_tick(&mut self,_:&mut S,_:Self::Item,_:(),_:i32)->Result<(),Self::Error>{Ok(())}
    fn use_on_release(&mut self,_:&mut S,_:Self::Item)->Result<bool,Self::Error>{Ok(false)}
    fn release_item(&mut self,_:&mut S,_:Self::Item,_:(),_:i32)->Result<(),Self::Error>{Ok(())}
    fn finish_item(&mut self,_:&mut S,item:Self::Item,_:())->Result<Self::Item,Self::Error>{
        let stack=item.expect("nonempty held food");
        let data=facts(stack.item).expect("validated food");
        // All admitted remainder foods are singleton, so the remainder
        // replaces the consumed slot even in a completely full inventory.
        let next=if let Some(remainder)=data.remainder {
            Some(Stack{item:remainder,count:1,wear:0})
        }else if stack.count>1 {
            Some(Stack{count:stack.count-1,..stack})
        }else{None};
        self.state.vitals.as_mut().expect("seeded vital state").eat(data.nutrition,data.saturation);
        self.eaten=Some(FoodUseResult::Eaten{item:stack.item,remainder:data.remainder});
        Ok(next)
    }
    fn set_using_flag(&mut self,_:&mut S,using:bool)->Result<(),Self::Error>{self.using=using;Ok(())}
    fn finish_vibration(&mut self,_:&mut S,_:Self::Item)->Result<(),Self::Error>{Ok(())}
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{normal_crafting::{Crafting, Slot, Mouse},catalog::Station, movement::Player};
    use macroquad::prelude::{Vec3,vec3};

    fn find(state:&Survival,item:Item)->usize {
        state.slots.iter().position(|p|p.is_some_and(|s|s.item==item)).expect("earned item in hotbar")
    }
    fn named(s:&'static str)->Item{catalog().item_from_java(s).unwrap()}
    fn craft(state:&mut Survival,station:Station, inputs:&[(Item,usize)]) {
        let mut editor=Crafting::new(state,station);
        for &(item,cell) in inputs {
            let hot=editor.hot.iter().position(|p|p.is_some_and(|s|s.item==item)).unwrap();
            editor.click(Slot::Hot(hot),Mouse::Left).unwrap();
            editor.click(Slot::Ingredient(cell),Mouse::Right).unwrap();
            if editor.cursor().is_some(){editor.click(Slot::Hot(hot),Mouse::Left).unwrap();}
        }
        assert!(editor.preview().is_some());
        editor.click(Slot::Output,Mouse::Left).unwrap();
        editor.close(state).unwrap();
    }
    #[test]
    fn food264_boundary_full_hunger_stack_remainder_and_legacy() {
        let (_,mut s)=Survival::for_exploration(42).unwrap();
        let bread=named("minecraft:bread");
        let stew=named("minecraft:mushroom_stew");
        let bowl=named("minecraft:bowl");
        // Isolated ownership fixture for full-inventory and stacked food
        // boundary testing; not an acquisition route or a game command.
        s.slots[0]=Some(Stack{item:bread,count:2,wear:0});
        let mut f=FoodUse::default();
        assert_eq!(f.advance(&mut s,0,true,true,true,40),FoodUseResult::Full);
        assert_eq!(s.count(bread),2);
        for _ in 0..6 {
            s.vitals.as_mut().unwrap().exhaust(40.);
            s.tick_vitals(12);
        }
        assert!(s.vitals().unwrap().food<20);
        assert!(matches!(f.advance(&mut s,0,true,true,true,0),FoodUseResult::Eating{remaining:32,..}));
        assert_eq!(f.advance(&mut s,1,true,false,true,32),FoodUseResult::Cancelled);
        assert_eq!(s.count(bread),2);
        assert!(matches!(f.advance(&mut s,0,true,true,true,0),FoodUseResult::Eating{remaining:32,..}));
        assert_eq!(f.advance(&mut s,0,false,false,true,32),FoodUseResult::Cancelled);
        assert!(matches!(f.advance(&mut s,0,true,true,true,0),FoodUseResult::Eating{remaining:32,..}));
        assert_eq!(f.advance(&mut s,0,true,false,true,32),FoodUseResult::Eaten{item:bread,remainder:None});
        assert_eq!(s.count(bread),1);
        assert_eq!(f.advance(&mut s,0,true,false,true,300),FoodUseResult::Idle);
        assert_eq!(s.count(bread),1);
        let stone=Stack{item:Item::Cobblestone,count:64,wear:0};
        s.slots.fill(Some(stone));s.storage.fill(Some(stone));
        s.slots[0]=Some(Stack{item:stew,count:1,wear:0});
        assert!(matches!(f.advance(&mut s,0,true,true,true,0),FoodUseResult::Eating{..}));
        assert_eq!(f.advance(&mut s,0,true,false,true,32),FoodUseResult::Eaten{item:stew,remainder:Some(bowl)});
        assert_eq!(s.slots[0],Some(Stack{item:bowl,count:1,wear:0}));
        assert_eq!(s.count(Item::Cobblestone),(8+27)*64);
        let (_,mut legacy)=Survival::new_ordinary_v16().unwrap();
        legacy.slots[0]=Some(Stack{item:bread,count:1,wear:0});
        assert_eq!(f.advance(&mut legacy,0,true,true,true,100),FoodUseResult::Idle);
        assert_eq!(legacy.count(bread),1);
    }
    #[test]
    fn food264_natural_seed_route_to_stew_and_eat() {
        let (mut w,mut s)=Survival::for_exploration(42).unwrap();
        let mut p=Player::spawn(&w);
        let spawn=p.position();
        let dist=|c:Cell| (Vec3::from_array(c.map(|i|i as f32))-spawn).length();
        let target=|key:&str|w.cells().filter(|&c|w.block_at(c).and_then(mushroom_key)==Some(key))
            .min_by(|a,b|dist(*a).total_cmp(&dist(*b))).unwrap();
        let red=target("minecraft:red_mushroom");
        let brown=target("minecraft:brown_mushroom");
        let wood=w.cells().filter(|&c|w.material(c)==Some(crate::Material::Wood))
            .min_by(|a,b|dist(*a).total_cmp(&dist(*b))).unwrap();
        eprintln!("seed42 spawn {spawn:?}; red {red:?}, brown {brown:?}, log {wood:?}");
        for cell in [red,brown,wood] {
            let before=s.drops.len();
            assert_eq!(s.mine(&mut w,Some(cell),true,0,1000),super::super::Mining::Broken);
            assert_eq!(s.drops.len(),before+1);
            assert_eq!(s.pickup(cell.map(|v|v as f32+0.5),100),1);
        }
        for (input,cell) in [(Item::Log,0)] {craft(&mut s,Station::Hands,&[(input,cell)]);}
        // Existing workstation and plank recipes, ordinary inventory UI model.
        craft(&mut s,Station::Hands,&[(Item::Planks,0),(Item::Planks,1),(Item::Planks,3),(Item::Planks,4)]);
        let table=Item::Workbench;
        assert_eq!(s.count(table),1);
        let floor=(p.position().floor().as_ivec3()-macroquad::prelude::IVec3::Y).to_array();
        let (next,anchor)=(-2..=2).flat_map(|dx|(-2..=2).flat_map(move|dz|(-2..=2).map(move|dy|[floor[0]+dx,floor[1]+dy,floor[2]+dz])))
            .map(|anchor|([anchor[0],anchor[1]+1,anchor[2]],anchor))
            .find(|&(next,anchor)|next[0]!=floor[0] && w.solid(anchor)&&!w.solid(next)&&p.can_place(next)
                && (Vec3::from_array(next.map(|v|v as f32))+Vec3::splat(0.5)-p.position()).length()<4.)
            .expect("real open neighboring terrain face");
        assert!(s.place_against(&mut w,next,anchor,find(&s,table)));
        assert_eq!(s.count(table),0);
        assert_eq!(w.material(next),Some(crate::Material::CraftingTable));
        // Obtain second natural log for bowls.
        let wood2=w.cells().filter(|&c|w.material(c)==Some(crate::Material::Wood))
            .min_by(|a,b|dist(*a).total_cmp(&dist(*b))).unwrap();
        assert_eq!(s.mine(&mut w,Some(wood2),true,0,1000),super::super::Mining::Broken);
        assert_eq!(s.pickup(wood2.map(|v|v as f32+0.5),100),1);
        craft(&mut s,Station::Hands,&[(Item::Log,0)]);
        craft(&mut s,Station::Workbench,&[(Item::Planks,0),(Item::Planks,2),(Item::Planks,4)]);
        let bowl=named("minecraft:bowl");
        let stew=named("minecraft:mushroom_stew");
        assert_eq!(s.count(bowl),4);
        craft(&mut s,Station::Hands,&[(bowl,0),(named("minecraft:red_mushroom"),1),(named("minecraft:brown_mushroom"),3)]);
        assert_eq!(s.count(bowl),3);
        assert_eq!(s.count(stew),1);
        // Unmodified physical cliff route provides genuine hunger (same as Vitals test).
        let (yaw,_)=crate::exploration264::opening_angles(&w,p.eye());
        let right=vec3(yaw.sin(),0.,-yaw.cos()).cross(Vec3::Y);
        for _ in 0..74{s.advance_vitals_player(&mut p,&w,right,false,1./60.);}
        for _ in 0..100{s.advance_vitals_player(&mut p,&w,Vec3::ZERO,false,1./60.);}
        s.tick_vitals(480);
        let before=s.vitals().unwrap();
        assert!(before.food<20 && before.health<20.);
        let slot=find(&s,stew);
        let mut use_clock=FoodUse::default();
        assert!(matches!(use_clock.advance(&mut s,slot,true,true,true,0),FoodUseResult::Eating{remaining:32,..}));
        assert!(matches!(use_clock.advance(&mut s,slot,true,false,true,31),FoodUseResult::Eating{remaining:1,..}));
        assert_eq!(s.vitals().unwrap(),before);
        let partial=tempfile::tempdir().unwrap();
        let prior=partial.path().join("partial.json");
        s.save(&w,&prior).unwrap();
        let (_,mut reopened)=Survival::open(&prior).unwrap();
        assert_eq!(FoodUse::default().advance(&mut reopened,slot,true,false,true,32),FoodUseResult::Idle);
        assert_eq!(reopened.count(stew),1);
        assert_eq!(reopened.vitals().unwrap(),before);
        assert_eq!(use_clock.advance(&mut s,slot,true,false,false,1),FoodUseResult::Cancelled);
        assert_eq!(s.count(stew),1);
        assert!(matches!(use_clock.advance(&mut s,slot,true,true,true,0),FoodUseResult::Eating{remaining:32,..}));
        assert_eq!(use_clock.advance(&mut s,slot,true,false,true,32),FoodUseResult::Eaten{item:stew,remainder:Some(bowl)});
        let after=s.vitals().unwrap();
        assert_eq!(after.food,(before.food+6).min(20));
        assert_eq!(after.saturation,(before.saturation+7.2000003).min(after.food as f32));
        assert_eq!(s.count(stew),0);
        assert_eq!(s.count(bowl),4);
        assert_eq!(after.health,before.health);
        s.tick_vitals(40);
        assert!(s.vitals().unwrap().health>after.health);
        p.remember(&mut w,yaw,0.);
        let tmp=tempfile::tempdir().unwrap();
        let path=tmp.path().join("food.json");
        s.save(&w,&path).unwrap();
        let bytes=std::fs::read(&path).unwrap();
        let (w2,s2)=Survival::open(&path).unwrap();
        assert_eq!(s2.vitals(),s.vitals());
        assert_eq!(s2.count(bowl),4);
        assert_eq!(s2.count(stew),0);
        s2.save(&w2,&path).unwrap();
        assert_eq!(bytes,std::fs::read(&path).unwrap());
    }
}

#[cfg(test)]
#[test]
#[ignore="read-only exploration route survey"]
fn food264_survey_nearby_mushrooms() {
    use macroquad::prelude::Vec3;
    for seed in (6..=200).filter(|&seed|atomic_voxelgen::Generator::new(seed).biome(0,5)=="Forest").take(12) {
        let (w,_)=Survival::for_exploration(seed).unwrap();
        let p=crate::movement::Player::spawn(&w);
        let pos=p.position();
        let dist=|c:Cell|(Vec3::from_array(c.map(|v|v as f32))-pos).length();
        let mut cells:Vec<_>=w.cells().filter(|&c|w.block_at(c).and_then(mushroom_key).is_some()).collect();
        cells.sort_unstable_by(|a,b| dist(*a).total_cmp(&dist(*b)));
        let near:Vec<_>=cells.iter().take(4).map(|c|(*c,dist(*c))).collect();
        eprintln!("seed {seed} spawn {pos:?} near {near:?}");
        if near.get(1).is_some_and(|p|p.1<8.) {break;}
    }
}

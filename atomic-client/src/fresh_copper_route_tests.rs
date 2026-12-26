//! Earned physical route to the actual v16 source copper vein. Test-only:
//! no item injection, world edits, teleport, fake ore cell or second loot RNG.
use super::*;

const COPPER_KEY:&str="minecraft:copper_ore";
const RAW:Item=Item::Named("minecraft:raw_copper");
const INGOT:Item=Item::Named("minecraft:copper_ingot");
const MAX_SECOND_RAY_COVER:usize=8;
// First two exact bound-4 draws from the separately extracted original MIT
// donor primitive (ore-rng264/donor_reference.py, repeated bounds [4;5]).
// This is an Atomic stream witness, not Java named sequence parity.
const RNG:[(&str,&str);3]=[
    ("5d9fa095462ac77a","23bd3d16f45d2f73"),
    ("40a06841f27d645c","3b277e8097e229d8"),
    ("6b132468059ca97e","1659f4d847b8716c"),
];
fn save_snapshot(w:&World,s:&Survival,p:&std::path::Path,stage:usize)->Vec<u8>{
    s.save(w,p).unwrap();
    let saved=std::fs::read(p).unwrap();
    let d:serde_json::Value=serde_json::from_slice(&saved).unwrap();
    assert_eq!(d["version"],16);
    assert_eq!(d["world"]["version"],13);
    assert_eq!(d["world"]["survival_format"],"atomic-survival-geology-v16-u5-u6-copper-lapis-seed42-ore-rng-v1");
    assert_eq!(d["stochastic_ore_rng"]["lo"],RNG[stage].0);
    assert_eq!(d["stochastic_ore_rng"]["hi"],RNG[stage].1);
    saved
}
fn world_keys(w:&World)->BTreeMap<Cell,String>{
    w.cells().map(|c|{
        let key=match w.block_at(c).unwrap(){BlockAt::Legacy(m)=>m.catalog_id(),BlockAt::Shared(e)=>e.java_key(),BlockAt::Native(..)=>panic!("legacy ore fixture received exploration cell")};
        (c,key.to_owned())
    }).collect()
}
fn copper_cells(w:&World)->BTreeSet<Cell>{
    w.cells().filter(|&c|target_matches(w,c,COPPER_KEY)).collect()
}
fn second_target(w:&World,path:&[Cell],first:Cell,sources:&BTreeSet<Cell>)->(Cell,usize){
    let foot=*path.last().unwrap();
    let feet=vec3(foot[0] as f32+0.5,foot[1] as f32,foot[2] as f32+0.5);
    let supports:BTreeSet<_>=path.iter().map(|&[x,y,z]|[x,y-1,z]).collect();
    let primary:BTreeSet<_>=(first[1]+1..=foot[1]+1).map(|j|[first[0],j,first[2]]).collect();
    let mut candidates=sources.iter().copied().filter(|&c|c!=first&&c[1]==first[1]
        &&(center(c)-feet).length()<=PICKUP_WITNESS_RADIUS-0.01&&!supports.contains(&c)).collect::<Vec<_>>();
    candidates.sort_by_key(|&[x,y,z]|((x-foot[0]).pow(2)+(z-foot[2]).pow(2),-y,x,z));
    for c in candidates {
        let clearance:Vec<_>=(c[1]+1..=foot[1]+1).map(|j|[c[0],j,c[2]]).collect();
        if clearance.iter().any(|q|supports.contains(q)||cover(w,*q).is_none()) {continue;}
        // Preflight an actual near, supported candidate and count all
        // additional solid cover (overlap with first access is free).
        let extra=1+clearance.iter().filter(|q|!primary.contains(*q)&&cover(w,**q)!=Some(Cover::Air)).count();
        return (c,extra);
    }
    panic!("no real copper neighbor within the physical final stair reach and pickup radius")
}
fn transfer(ed:&mut crate::survival_app::normal_furnace_view::Editor,s:&mut Survival,it:Item,dest:crate::survival_app::normal_furnace_view::Slot,count:u16){
    use crate::survival_app::normal_furnace_view::Slot as F;
    let src=match stored_slot(s,it){Slot::Hot(i)=>F::Hot(i),Slot::Bag(i)=>F::Bag(i),_=>unreachable!()};
    ed.click(s,src,Mouse::Left).unwrap();
    for _ in 0..count{ed.click(s,dest,Mouse::Right).unwrap();}
    if ed.cursor().is_some(){ed.click(s,src,Mouse::Left).unwrap();}
    assert!(ed.cursor().is_none());
}
#[test]
fn fresh_v16_earned_copper_route_two_natural_blocks_smelt_and_reopen(){
    let rules:serde_json::Value=serde_json::from_str(include_str!("../assets/recipe-rules-26.4.json")).unwrap();
    let smelt=&rules["recipes"]["minecraft:copper_ingot_from_smelting_raw_copper"];
    assert_eq!(smelt["ingredient"],serde_json::json!(["minecraft:raw_copper"]));
    assert_eq!(smelt["result"],serde_json::json!({"item":"minecraft:copper_ingot","count":1}));
    assert_eq!(smelt["station"],"smelting");assert_eq!(smelt["ticks"],200);
    assert_eq!(smelt["experience"].as_f64().unwrap(),0.7);
    let programs:serde_json::Value=serde_json::from_str(include_str!("../assets/loot-uniform-v2-26.4.json")).unwrap();
    let copper=programs["rows"].as_array().unwrap().iter().find(|r|r["owner"]==COPPER_KEY).unwrap();
    assert_eq!(copper["sha256"],"84402c68ff44d2ac53d120428693d70327dad6bc46765bc27ee5688873b3332b");
    assert_eq!(crate::registry264::registry().state_id(COPPER_KEY,&[]),Some(33224));
    let tmp=tempfile::tempdir().unwrap();let p=tmp.path().join("survival.json");
    // Use the exact new production constructor even before the later default
    // selector changes. No prepared inventory or coordinate inserted here.
    let (mut w,mut s)=Survival::new_ordinary_v16().unwrap();
    assert!(w.ore_geology&&w.stochastic_ore_geology);
    assert!(s.slots.iter().all(Option::is_none)&&s.storage.iter().all(Option::is_none));
    assert!(s.drops.is_empty());
    let sources=copper_cells(&w);assert_eq!(sources.len(),71);
    assert!(w.cells().all(|c|!target_matches(&w,c,"minecraft:lapis_ore")&&!target_matches(&w,c,"minecraft:deepslate_lapis_ore")));
    save_snapshot(&w,&s,&p,0);
    let mut ctl=OrdinaryControls::new(&w);
    let furnace=earn_iron_pick(&mut ctl,&mut w,&mut s);
    assert_eq!(s.count(RAW),0);assert_eq!(s.count(INGOT),0);
    let xp_before=s.experience_total;
    // Let the existing iron furnace burn cool completely before leaving;
    // do not claim its stale remaining fuel survived the long expedition.
    let old_burn=s.thermal[&furnace].burn();assert!(old_burn>0);
    assert_eq!(s.tick_thermal(old_burn.try_into().unwrap()),0);
    assert_eq!(s.thermal[&furnace].burn(),0);
    let (target,path,max_uses)=locate(&w,&ctl.player,COPPER_KEY);
    assert_eq!(target,[-7,-43,-5]);
    let (second,extra)=second_target(&w,&path,target,&sources);
    assert!(sources.contains(&second));
    // Use the actually earned stone pick if its durability budget suffices
    // for both access shafts; otherwise use the actually earned iron pick.
    let stone_wear=s.slots[hot(&s,Item::StonePickaxe)].unwrap().wear;
    let stone_left=usize::from(catalog().item(Item::StonePickaxe).durability-stone_wear);
    // The second access may have diagonal occluders outside its own
    // column. Bound all such actual ray-cover breaks before choosing a pick.
    let budget=max_uses+1+MAX_SECOND_RAY_COVER;
    let pick=if budget<stone_left{Item::StonePickaxe}else{IRON_PICK};
    let initial_wear=s.slots[hot(&s,pick)].unwrap().wear;
    let pick_cap=catalog().item(pick).durability;
    assert!(budget<usize::from(pick_cap-initial_wear));
    eprintln!("copper source {target:?} second {second:?}; {} stair steps, first {max_uses}, second vertical estimate {extra}, bounded total {budget}; stone remaining {stone_left}, chose {}",path.len()-1,catalog().item(pick).java_key);
    let before=world_keys(&w);
    let start=path[0];ctl.walk_surface(&w,[start[0],0,start[2]]);
    let start_mined=ctl.mined_cells.len();let start_frames=ctl.movement_frames;
    for &[x,y,z] in path.iter().skip(1){
        for j in (y..=y+2).rev(){mine_cover_with(&mut ctl,&mut w,&mut s,[x,j,z],pick);}
        assert!(w.solid([x,y-1,z]));
        ctl.walk_step(&w,vec3(x as f32+0.5,y as f32,z as f32+0.5),false);
    }
    let foot=*path.last().unwrap();assert_eq!(ctl.player.position().y,foot[1] as f32);
    save_snapshot(&w,&s,&p,0); // deterministic cover never advances ore RNG
    let mut yields=Vec::new();
    let supports:BTreeSet<_>=path.iter().map(|&[x,y,z]|[x,y-1,z]).collect();
    let mut side_cover=Vec::new();
    for (i,c) in [target,second].into_iter().enumerate(){
        if i==0 {
            for j in (c[1]+1..=foot[1]+1).rev(){mine_cover_with(&mut ctl,&mut w,&mut s,[c[0],j,c[2]],pick);}
        } else {
            // Look at the actual second ore. Clear only a known plain
            // ray obstruction, never a support or another ore. This is a
            // bounded physical access strategy, not an arbitrary edit.
            loop {
                let hit=ray_from(&w,ctl.player.eye(),c).expect("ordinary reachable second copper ray");
                if hit.cell==c {break;}
                assert!(side_cover.len()<MAX_SECOND_RAY_COVER,"bounded second ore clearance exhausted");
                assert!(!supports.contains(&hit.cell),"second ore ray would cut a stair support {:?}",hit.cell);
                assert!(matches!(cover(&w,hit.cell),Some(Cover::Plain(..))),"unsupported second ore ray cover {:?}",hit.cell);
                assert!((center(hit.cell)-ctl.player.position()).length()<=PICKUP_WITNESS_RADIUS);
                side_cover.push(hit.cell);
                let Cover::Plain(key,out)=cover(&w,hit.cell).unwrap() else {unreachable!()};
                let h=harvest264::dry_plan(key,Some(catalog().item(pick).java_key.as_str()),s.slots[hot(&s,pick)].unwrap().wear).unwrap();
                assert!(h.can_harvest&&h.wear==1);
                assert_eq!(ctl.mine_counted_aimed(&mut w,&mut s,hit.cell,c,Some(pick),Some((out,1..=1)),h.ticks as u16,1),1);
            }
        }
        assert!(target_matches(&w,c,COPPER_KEY));
        let wear=s.slots[hot(&s,pick)].unwrap().wear;
        let h=harvest264::dry_plan(COPPER_KEY,Some(catalog().item(pick).java_key.as_str()),wear).unwrap();
        assert!(h.can_harvest&&h.wear==1);
        let count=ctl.mine_counted_here(&mut w,&mut s,c,Some(pick),Some((RAW,2..=5)),h.ticks as u16,1);
        assert_eq!(count,2,"independent first two bound-4 draws");
        yields.push(count);save_snapshot(&w,&s,&p,i+1);
    }
    let raw_count=s.count(RAW);assert_eq!(raw_count,4);assert_eq!(s.experience_total,xp_before);
    let wear=s.slots[hot(&s,pick)].unwrap().wear;
    assert_eq!(usize::from(wear-initial_wear),ctl.mined_cells.len()-start_mined);
    assert!(usize::from(wear-initial_wear)<=budget);
    let mined=ctl.mined_cells[start_mined..].to_vec();
    let mut expected=before;
    for c in &mined{assert!(expected.remove(c).is_some());}
    assert_eq!(world_keys(&w),expected,"only observed real LMB targets may disappear");
    let mut remaining=sources.clone();assert!(remaining.remove(&target));assert!(remaining.remove(&second));
    assert_eq!(copper_cells(&w),remaining,"all other donor ore cells untouched");
    for &[x,y,z] in path.iter().rev().skip(1){
        assert!(w.solid([x,y-1,z]));ctl.walk_step(&w,vec3(x as f32+0.5,y as f32,z as f32+0.5),true);
    }
    assert!(dry_grounded(&ctl.player,&w));assert_eq!(surface_cell(&ctl.player),[start[0],0,start[2]]);assert_eq!(ctl.player.position().y,1.);
    ctl.direct(&w,furnace,false);assert_eq!(w.material(furnace),Some(Material::Furnace));
    use crate::survival_app::normal_furnace_view::{Editor,Slot as F};
    let fuel=crate::thermal264::fuel(crate::thermal264::Station::Furnace,"minecraft:oak_planks").unwrap();
    assert_eq!(fuel.0,300);
    let fuel_count=(u32::from(raw_count)*200).div_ceil(fuel.0) as u16;
    assert_eq!(fuel_count,3);
    let planks=s.count(Item::Planks);assert!(planks>=fuel_count,"earned fuel budget");
    let mut ed=Editor::new(furnace);transfer(&mut ed,&mut s,RAW,F::Input,raw_count);transfer(&mut ed,&mut s,Item::Planks,F::Fuel,fuel_count);ed.close(&mut s).unwrap();
    assert_eq!(s.count(RAW),0);assert_eq!(s.count(Item::Planks),planks-fuel_count);
    assert_eq!(s.tick_thermal(199),0);assert_eq!(s.tick_thermal(1),1);
    assert_eq!(s.tick_thermal(200*(raw_count-1)),usize::from(raw_count-1));
    let out=s.thermal[&furnace].stack(ThermalSlot::Output).unwrap();assert_eq!((out.item.as_str(),out.count),("minecraft:copper_ingot",raw_count));
    assert_eq!(s.thermal[&furnace].burn(),101);
    let mut ed=Editor::new(furnace);ed.click(&mut s,F::Output,Mouse::Left).unwrap();ed.close(&mut s).unwrap();
    assert_eq!(s.count(INGOT),raw_count);assert!(s.thermal[&furnace].stack(ThermalSlot::Output).is_none());
    let xp=s.experience_total;assert!((2..=3).contains(&(xp-xp_before)),"4×0.7 smelting XP only");
    let saved=save_snapshot(&w,&s,&p,2);
    for _ in 0..2{
        let (w,s)=Survival::open(&p).unwrap();assert!(w.stochastic_ore_geology);
        assert_eq!(world_keys(&w),expected);assert_eq!(copper_cells(&w),remaining);
        assert_eq!(s.count(INGOT),raw_count);assert_eq!(s.count(RAW),0);assert_eq!(s.count(Item::Planks),planks-fuel_count);
        assert_eq!(s.slots[hot(&s,pick)].unwrap().wear,wear);assert_eq!(s.experience_total,xp);assert_eq!(s.thermal[&furnace].burn(),101);
        assert_eq!(save_snapshot(&w,&s,&p,2),saved);
    }
    eprintln!("fresh copper: mined {yields:?} raw from {target:?} and {second:?}, {raw_count} exact ingots with {fuel_count} earned planks; second access actual ray cover {side_cover:?}; pick wear {initial_wear}->{wear}/{pick_cap}, {} real removed cells, {} collision sweep frames, two exact reopens",mined.len(),ctl.movement_frames-start_frames);
}

#[test]
fn existing_actual_v15_excavation_survives_v16_reader_without_new_ore_or_rng(){
    let tmp=tempfile::tempdir().unwrap();let p=tmp.path().join("survival.json");
    let (mut w,mut s)=Survival::new_ordinary_v15().unwrap();
    assert!(w.ore_geology&&!w.stochastic_ore_geology);assert!(copper_cells(&w).is_empty());
    let mut ctl=OrdinaryControls::new(&w);
    let c=[0,2,4];let ticks=catalog().state(Material::Wood.catalog_id(),"default").unwrap().hand_ticks;
    ctl.mine(&mut w,&mut s,c,None,Some(Item::Log),ticks,0);
    let expected=world_keys(&w);s.save(&w,&p).unwrap();let previous=std::fs::read(&p).unwrap();
    let d:serde_json::Value=serde_json::from_slice(&previous).unwrap();
    assert_eq!(d["version"],15);assert_eq!(d["world"]["version"],12);assert!(d.get("stochastic_ore_rng").is_none());
    for _ in 0..2{
        let (w,s)=Survival::open(&p).unwrap();assert!(w.ore_geology&&!w.stochastic_ore_geology);
        assert!(!w.solid(c));assert_eq!(world_keys(&w),expected);assert!(copper_cells(&w).is_empty());
        assert_eq!(s.count(Item::Log),1);s.save(&w,&p).unwrap();assert_eq!(std::fs::read(&p).unwrap(),previous);
    }
}

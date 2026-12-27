use super::*;
use crate::survival::Survival;
use serde_json::{Value,json};

fn creative_doc() -> (tempfile::TempDir,std::path::PathBuf,Value) {
    let dir=tempfile::tempdir().unwrap();let p=dir.path().join("world.json");
    World::create_exploration(&p,42).unwrap();
    let d=serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();(dir,p,d)
}

#[test]
fn creative_actual_saved_hotbar_roundtrips_with_empty_and_registered_choices() {
    let (_dir,p,mut d)=creative_doc();
    let slots=json!(["minecraft:grass_block",null,"minecraft:stone","minecraft:oak_log",
                     "minecraft:black_concrete",null,"minecraft:spruce_planks","minecraft:black_concrete",null]);
    d["creative_hotbar"]=json!({"selected":6,"slots":slots});
    fs::write(&p,serde_json::to_vec(&d).unwrap()).unwrap();
    let w=World::open(&p).expect("actual V2 hotbar must restore");
    w.save(&p).unwrap();let saved:Value=serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
    assert_eq!(saved["creative_hotbar"],d["creative_hotbar"]);
}

#[test]
fn ordinary_survival_selected_and_exact_stacks_roundtrip_without_reset() {
    let dir=tempfile::tempdir().unwrap();let p=dir.path().join("world.json");
    crate::survival_app::write_exploration_world(&p,2).unwrap();
    let mut d:Value=serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
    d["selected_hotbar"]=json!(5);
    d["slots"][0]=json!({"item":"atomic:planks","count":7,"wear":0});
    d["slots"][5]=json!({"item":"atomic:wooden_pickaxe","count":1,"wear":3});
    fs::write(&p,serde_json::to_vec(&d).unwrap()).unwrap();
    let (w,s)=Survival::open(&p).expect("actual V2 selected slot must restore");
    s.save(&w,&p).unwrap();let saved:Value=serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
    assert_eq!(saved["selected_hotbar"],5);assert_eq!(saved["slots"],d["slots"]);
}

#[test]
fn ui_snapshot_is_authoritative_and_v1_remains_byte_identical() {
    use crate::{creative_palette::{Palette,Selection},shared_cubes::CubeRegistry};
    let (_dir,p,_)=creative_doc();
    let mut w=World::open(&p).unwrap();
    assert!(w.restored_creative_hotbar().is_none());
    let mut palette=Palette::new();
    let original=fs::read(&p).unwrap();
    w.remember_creative_hotbar(&palette.slots,0).unwrap();w.save(&p).unwrap();
    assert_eq!(fs::read(&p).unwrap(),original,"absent V2 default must remain absent");
    let cube=CubeRegistry::embedded().by_java("minecraft:black_concrete").unwrap();
    palette.slots[0]=None;
    palette.slots[4]=Some(Selection::Shared(cube));palette.slots[7]=Some(Selection::Shared(cube));
    w.remember_creative_hotbar(&palette.slots,7).unwrap();w.save(&p).unwrap();
    let w=World::open(&p).unwrap();let (slots,selected)=w.restored_creative_hotbar().unwrap();
    assert_eq!(selected,7);
    assert_eq!(slots.map(|s|s.and_then(crate::hotbar_save264::selection_id)),
               palette.slots.map(|s|s.and_then(crate::hotbar_save264::selection_id)));
    let legacy=include_bytes!("../tests/fixtures/stream264/seed42-creative-v1.json");
    fs::write(&p,legacy).unwrap();let mut old=World::open(&p).unwrap();
    old.remember_creative_hotbar(&palette.slots,7).unwrap();old.save(&p).unwrap();
    assert_eq!(fs::read(&p).unwrap(),legacy);
}

#[test]
fn creative_bad_hotbar_never_overwrites_existing_bytes() {
    let (_dir,p,original)=creative_doc();let good=World::open(&p).unwrap();
    let baseline=json!({"selected":2,"slots":["minecraft:grass_block",null,"minecraft:stone","minecraft:oak_log",null,null,null,null,null]});
    let mut bad=vec![Value::Null,json!({"selected":9,"slots":baseline["slots"]}),
        json!({"selected":-1,"slots":baseline["slots"]}),json!({"selected":0,"slots":[null]}),
        json!({"selected":0,"slots":[null,null,null,null,null,null,null,null,null,null]}),
        json!({"selected":0,"slots":["minecraft:not_registered",null,null,null,null,null,null,null,null]}),
        json!({"selected":0,"slots":["minecraft:oak_planks",null,null,null,null,null,null,null,null]}),
        json!({"selected":0,"slots":baseline["slots"],"unknown":false})];
    for value in bad.drain(..){
        let mut d=original.clone();d["creative_hotbar"]=value;
        let bytes=serde_json::to_vec(&d).unwrap();fs::write(&p,&bytes).unwrap();
        assert!(World::open(&p).is_err());assert!(good.save(&p).is_err());
        assert_eq!(fs::read(&p).unwrap(),bytes);
    }
    let mut d=original.clone();d["creative_hotbar"]=baseline;
    let duplicate=serde_json::to_string(&d).unwrap().replace("\"selected\":2","\"selected\":2,\"selected\":3");
    fs::write(&p,duplicate.as_bytes()).unwrap();
    assert!(World::open(&p).is_err());assert!(good.save(&p).is_err());assert_eq!(fs::read(&p).unwrap(),duplicate.as_bytes());
    d["terrain"]["version"]=json!(1);
    fs::write(&p,serde_json::to_vec(&d).unwrap()).unwrap();assert!(World::open(&p).is_err());
}

#[test]
fn survival_snapshot_selected_default_and_malformed_rollback() {
    let dir=tempfile::tempdir().unwrap();let p=dir.path().join("world.json");
    let (w,mut s)=Survival::for_exploration(2).unwrap();
    s.save(&w,&p).unwrap();let original=fs::read(&p).unwrap();
    assert_eq!(s.selected_slot(),0);s.remember_selected(&w,0);s.save(&w,&p).unwrap();
    assert_eq!(fs::read(&p).unwrap(),original);
    s.remember_selected(&w,8);s.save(&w,&p).unwrap();
    let (w,mut s)=Survival::open(&p).unwrap();assert_eq!(s.selected_slot(),8);
    s.remember_selected(&w,0);s.save(&w,&p).unwrap();
    assert_eq!(serde_json::from_slice::<Value>(&fs::read(&p).unwrap()).unwrap()["selected_hotbar"],0);
    let base:Value=serde_json::from_slice(&original).unwrap();
    for value in [Value::Null,json!(9),json!(-1),json!("2"),json!(2.5)] {
        let mut d=base.clone();d["selected_hotbar"]=value;
        let bytes=serde_json::to_vec(&d).unwrap();fs::write(&p,&bytes).unwrap();
        assert!(Survival::open(&p).is_err());assert!(s.save(&w,&p).is_err());
        assert_eq!(fs::read(&p).unwrap(),bytes);
    }
    let mut d=base.clone();d["selected_hotbar"]=json!(2);
    let duplicated=serde_json::to_string(&d).unwrap().replace("\"selected_hotbar\":2","\"selected_hotbar\":2,\"selected_hotbar\":5");
    fs::write(&p,duplicated.as_bytes()).unwrap();
    assert!(Survival::open(&p).is_err());assert!(s.save(&w,&p).is_err());assert_eq!(fs::read(&p).unwrap(),duplicated.as_bytes());
    d["world"]["terrain"]["version"]=json!(1);
    fs::write(&p,serde_json::to_vec(&d).unwrap()).unwrap();assert!(Survival::open(&p).is_err());
    // A legacy seeded Survival save remains byte-identical even after UI
    // changes selected position. Canonicalize the V1 fixture before compare.
    d.as_object_mut().unwrap().remove("selected_hotbar");
    fs::write(&p,serde_json::to_vec(&d).unwrap()).unwrap();
    let (old,mut state)=Survival::open(&p).unwrap();state.save(&old,&p).unwrap();
    let legacy=fs::read(&p).unwrap();state.remember_selected(&old,8);state.save(&old,&p).unwrap();
    assert_eq!(fs::read(&p).unwrap(),legacy);assert_eq!(state.selected_slot(),0);
}

#[test]
fn creative_legacy_labels_follow_real_block_ids_and_pinned_ru_dictionary() {
    use crate::creative_palette::Selection;
    let rows=[
        (Material::Grass,"Grass Block","Дёрн"),
        (Material::Dirt,"Dirt","Земля"),(Material::Stone,"Stone","Камень"),
        (Material::Wood,"Oak Log","Дубовое бревно"),(Material::Planks,"Oak Planks","Дубовые доски"),
        (Material::CraftingTable,"Crafting Table","Верстак"),(Material::Cobblestone,"Cobblestone","Булыжник"),
        (Material::CoalOre,"Coal Ore","Угольная руда"),(Material::IronOre,"Iron Ore","Железная руда"),
        (Material::Furnace,"Furnace","Печь"),(Material::OakFenceGate,"Oak Fence Gate","Дубовые ворота"),
        (Material::CoalBlock,"Block of Coal","Угольный блок"),(Material::IronBlock,"Block of Iron","Железный блок"),
        (Material::RawIronBlock,"Block of Raw Iron","Блок рудного железа"),
        (Material::BlastFurnace,"Blast Furnace","Плавильная печь"),(Material::Smoker,"Smoker","Коптильня"),
    ];
    assert_eq!(rows.map(|r|r.0),Material::CATALOG);
    for (m,en,ru) in rows{
        assert!(crate::registry264::registry().item(m.java_block_id()).is_some(),"{m:?} must name an actual registered item/block");
        assert_eq!(Selection::Legacy(m).label(false),en,"{m:?}");
        assert_eq!(Selection::Legacy(m).label(true),ru,"{m:?}");
    }
    assert_eq!(crate::hotbar_save264::legacy_id(Material::Grass),Some("minecraft:grass_block"));
    assert_eq!(crate::hotbar_save264::legacy_id(Material::Wood),Some("minecraft:oak_log"));
}

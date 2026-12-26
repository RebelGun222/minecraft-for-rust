use super::*;
const CELL:Cell=[0,15,0];
const NEAR:[f32;3]=[0.5,15.5,0.5];
const AWAY:[f32;3]=[20.,20.,20.];
fn ground(age:u16)->Drop { Drop{cell:CELL,item:Item::Log,count:1,age} }

#[test]
fn ordinary_first_delay_then_unpicked_lifetime_is_independent_of_ui() {
    let (_,mut s)=Survival::for_exploration(42).unwrap();
    s.drops.push(ground(0));
    assert_eq!(s.pickup(NEAR,9),0);
    assert_eq!(s.drops[0].age,9);
    assert_eq!(s.pickup(NEAR,1),1);
    s.drops.push(ground(0));
    assert_eq!(s.advance_ground_drops(NEAR,5999,1,false),0);
    assert_eq!(s.drops[0].age,5999);
    assert_eq!(s.pickup(NEAR,0),0);
    assert_eq!(s.pickup(NEAR,1),0);
    assert!(s.drops.is_empty());
    assert_eq!(s.slots[0].unwrap().count,1);
}

#[test]
fn frame_batch_matches_tick_stepping_and_new_additions_do_not_age() {
    for (age,elapsed,collect,want) in [(5998,3,true,1),(5999,3,true,0),(5998,3,false,0),(0,10,true,1),(0,9,true,0),(2,u16::MAX,false,0)] {
        let (_,mut batched)=Survival::for_exploration(2).unwrap();
        let (_,mut stepped)=Survival::for_exploration(2).unwrap();
        batched.drops.extend([ground(age),ground(0)]);
        stepped.drops.push(ground(age));
        assert_eq!(batched.advance_ground_drops(NEAR,elapsed,1,collect),want);
        let mut sum=0;
        for _ in 0..elapsed {sum+=stepped.advance_ground_drops(NEAR,1,1,collect);}
        assert_eq!(sum,want);
        assert_eq!(batched.drops.pop(),Some(ground(0)));
        assert_eq!(batched.drops,stepped.drops);
    }
}

#[test]
fn save_at_5999_reopens_and_expires_once_and_legacy_stays_capped(){
    let (w,mut s)=Survival::for_exploration(42).unwrap();
    let temp=tempfile::tempdir().unwrap();let p=temp.path().join("world.json");
    s.drops.push(ground(0));assert_eq!(s.pickup(AWAY,5999),0);s.save(&w,&p).unwrap();
    let before=std::fs::read(&p).unwrap();
    let (w,mut resumed)=Survival::open(&p).unwrap();assert_eq!(resumed.drops,[ground(5999)]);
    assert_eq!(resumed.pickup(NEAR,1),0);resumed.save(&w,&p).unwrap();
    assert!(Survival::open(&p).unwrap().1.drops.is_empty());
    let mut doc:serde_json::Value=serde_json::from_slice(&before).unwrap();
    doc["drops"][0]["age"]=6000.into();std::fs::write(&p,serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(Survival::open(&p).is_err());
    doc.as_object_mut().unwrap().remove("life");
    doc["drops"][0]["age"]=11.into();std::fs::write(&p,serde_json::to_vec(&doc).unwrap()).unwrap();
    assert!(Survival::open(&p).is_err());
    doc["drops"][0]["age"]=10.into();std::fs::write(&p,serde_json::to_vec(&doc).unwrap()).unwrap();
    let (_,mut old)=Survival::open(&p).unwrap();assert_eq!(old.pickup(AWAY,u16::MAX),0);
    assert_eq!(old.drops,[ground(10)]);
}

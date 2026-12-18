//! Registry-free adapters for historical MIT Horizon column placement.
#![allow(dead_code)]
use super::block_pile::{FeatureWorld,StateProvider};
use crate::worldgen::horizon_worldgen_random::{InvalidBound,RandomSource};
#[path="../../vendor/horizon-block-column/block_column.rs"]
mod upstream;
#[allow(unused_imports)]
pub(crate) use upstream::{BlockColumnFeature,Layer};

#[derive(Clone,Debug)]
pub(crate) enum Allowed {
    AirStates(Vec<u32>),
    Matches {offset:[i32;3],states:Vec<u32>},
    All(Vec<Allowed>),
}
impl Allowed {
    fn test<W:FeatureWorld>(&self,world:&mut W,p:[i32;3])->Result<bool,W::Error>{
        match self{
            Self::AirStates(states)=>Ok(states.contains(&world.state_at(p)?)),
            Self::Matches{offset,states}=>{
                let at=std::array::from_fn(|i|p[i].wrapping_add(offset[i]));
                Ok(states.contains(&world.state_at(at)?))
            }
            Self::All(conditions)=>{
                for condition in conditions{if !condition.test(world,p)?{return Ok(false)}}
                Ok(true)
            }
        }
    }
}

#[derive(Clone,Debug)]
pub(crate) enum IntProvider{
    Fixed(i32),
    Uniform(i32,i32),
    BiasedToBottom(i32,i32),
    Weighted(Choices),
}
#[derive(Clone,Debug)]
pub(crate) struct Choices{options:Vec<(IntProvider,i32)>, total:i32}
impl IntProvider{
    pub(crate) fn weighted(options:Vec<(Self,i32)>)->Option<Self>{
        if options.is_empty(){return None}
        let total=options.iter().try_fold(0i32,|n,(_,weight)|{
            if *weight<=0{None}else{n.checked_add(*weight)}
        })?;
        Some(Self::Weighted(Choices{options,total}))
    }
    fn sample(&self,random:&mut impl RandomSource)->Result<i32,InvalidBound>{
        let span=|a:i32,b:i32| b.checked_sub(a).and_then(|n|n.checked_add(1)).filter(|&n|n>0).ok_or(InvalidBound);
        match self{
            Self::Fixed(n) if *n>=0=>Ok(*n),
            Self::Uniform(a,b) if *a>=0=>Ok(*a+random.next_int_bound(span(*a,*b)?)?),
            Self::BiasedToBottom(a,b) if *a>=0=>{
                let subset=random.next_int_bound(span(*a,*b)?)?+1;
                Ok(*a+random.next_int_bound(subset)?)
            }
            Self::Weighted(choices)=>{
                let mut index=random.next_int_bound(choices.total)?;
                for (value,weight) in &choices.options{
                    if index<*weight{return value.sample(random)}
                    index-=*weight;
                }
                Err(InvalidBound)
            }
            _=>Err(InvalidBound),
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::worldgen::{Legacy48,WorldRandom};
    use std::{collections::HashMap,convert::Infallible};
    fn name(state:u32)->String{
        match state{
            0=>"Block{minecraft:air}",1=>"Block{minecraft:stone}",2=>"Block{minecraft:water}[level=0]",
            3=>"Block{minecraft:cactus}[age=0]",4=>"Block{minecraft:cactus_flower}",
            5=>"Block{minecraft:cave_vines_plant}[berries=false]",6=>"Block{minecraft:cave_vines_plant}[berries=true]",
            7=>"Block{minecraft:kelp_plant}",8=>"Block{minecraft:sugar_cane}[age=0]",
            9=>"Block{minecraft:twisting_vines_plant}",10=>"Block{minecraft:dirt}",
            11=>"Block{minecraft:sand}",12=>"Block{minecraft:melon}",
            20..=23=>return format!("Block{{minecraft:kelp}}[age={state}]"),
            117..=125=>return format!("Block{{minecraft:twisting_vines}}[age={}]",state-100),
            223..=225=>return format!("Block{{minecraft:cave_vines}}[age={},berries=false]",state-200),
            323..=325=>return format!("Block{{minecraft:cave_vines}}[age={},berries=true]",state-300),
            _=>panic!("Unknown fixture state {state}"),
        }.into()
    }
    fn xyz(p:[i32;3])->String{format!("{},{},{}",p[0],p[1],p[2])}
    struct Scene<'a>{
        origin:[i32;3],step:[i32;3],mode:&'a str,kelp:bool,changed:HashMap<[i32;3],u32>,trace:Vec<String>,
    }
    impl Scene<'_>{
        fn distance(&self,p:[i32;3])->i32{(0..3).map(|i|(p[i]-self.origin[i])*self.step[i]).sum()}
        fn look(&self,p:[i32;3])->u32{
            if let Some(&state)=self.changed.get(&p){return state;}
            let k=self.distance(p);
            if matches!((self.mode,k),("wall_at_origin",0)|("wall_first",1)|("wall_second",2)|("wall_fourth",4))
                || (self.mode=="world_height" && !(-64..320).contains(&p[1])){1}
            else if self.kelp{2}else{0}
        }
    }
    impl FeatureWorld for Scene<'_>{
        type Error=Infallible;
        fn min_y(&self)->i32{-64}
        fn state_at(&mut self,p:[i32;3])->Result<u32,Self::Error>{
            let v=self.look(p);
            self.trace.push(format!("G,{},{}",xyz(p),name(v)));
            Ok(v)
        }
        fn is_empty(&mut self,p:[i32;3])->Result<bool,Self::Error>{
            let yes=self.look(p)==0;
            self.trace.push(format!("E,{},{}",xyz(p),u8::from(yes)));
            Ok(yes)
        }
        fn supports_up(&mut self,_:[i32;3],state:u32)->Result<bool,Self::Error>{Ok(state==1)}
        fn set_state(&mut self,p:[i32;3],state:u32,flags:i32)->Result<bool,Self::Error>{
            let yes=self.mode!="reject_writes"||self.distance(p).rem_euclid(2)==0;
            if yes{self.changed.insert(p,state);}
            self.trace.push(format!("W,{},{flags},{},{}",xyz(p),u8::from(yes),name(state)));
            Ok(yes)
        }
    }

    fn feature(name:&str)->([i32;3],BlockColumnFeature){
        use IntProvider::{Fixed,Uniform,BiasedToBottom};
        let air=||Allowed::AirStates(vec![0]);
        let w=|opts|IntProvider::weighted(opts).unwrap();
        let weighted=|opts:&[(u32,i32)]|StateProvider::weighted(opts).unwrap();
        let layer=|height,id|Layer{height,provider:StateProvider::Fixed(id)};
        let prop=|source,variants|StateProvider::random_property(source,variants).unwrap();
        let single_age=|base,ids:Vec<u32>| prop(StateProvider::Fixed(base),vec![(base,ids)]);
        let up=[0,1,0];let down=[0,-1,0];let east=[1,0,0];
        let (step,tip,allowed,layers)=match name {
            "cactus"=>(up,false,air(),vec![layer(BiasedToBottom(1,3),3),layer(w(vec![(Fixed(0),3),(Fixed(1),1)]),4)]),
            "cave_vine"|"cave_vine_in_moss"=>{
                let height=if name=="cave_vine"{w(vec![(Uniform(0,19),2),(Uniform(0,2),3),(Uniform(0,6),10)])}
                    else{w(vec![(Uniform(0,3),5),(Uniform(1,7),1)])};
                (down,true,air(),vec![Layer{height,provider:weighted(&[(5,4),(6,1)])},
                    Layer{height:Fixed(1),provider:prop(weighted(&[(200,4),(300,1)]),
                        vec![(200,(223..=225).collect()),(300,(323..=325).collect())])}])
            }
            "kelp"=>(up,true,Allowed::All(vec![
                Allowed::Matches{offset:[0,0,0],states:vec![2]},
                Allowed::Matches{offset:[0,1,0],states:vec![2]},
            ]),vec![layer(Uniform(0,9),7),Layer{height:Fixed(1),provider:single_age(19,(20..=23).collect())}]),
            "sugar_cane"=>(up,false,air(),vec![layer(BiasedToBottom(2,4),8)]),
            "twisting_vines"=>(up,true,air(),vec![layer(w(vec![(Uniform(0,7),10),(Uniform(1,15),2),(Fixed(0),3)]),9),
                Layer{height:Fixed(1),provider:single_age(100,(117..=125).collect())}]),
            "probe_base"|"probe_tip"=>(east,name=="probe_tip",air(),vec![layer(Uniform(1,3),10),layer(Fixed(2),11),layer(Fixed(1),12)]),
            "probe_zero"=>(up,false,air(),vec![layer(Fixed(0),1)]),
            _=>panic!("Unknown fixture feature {name}"),
        };
        (step,BlockColumnFeature::new(layers,step,allowed,tip).unwrap())
    }
    fn check<R:RandomSource>(case:&[&str],mut rng:R){
        let (step,feature)=feature(case[0]);
        let origin:Vec<i32>=case[3].split(',').map(|s|s.parse().unwrap()).collect();
        let origin=origin.try_into().unwrap();
        let mut scene=Scene{origin,step,mode:case[4],kelp:case[0]=="kelp",changed:HashMap::new(),trace:vec![]};
        let placed=feature.place(&mut scene,&mut rng,origin).unwrap();
        let key=&case[..5];
        assert_eq!(u8::from(placed).to_string(),case[5],"{key:?}");
        assert_eq!(rng.next_long(),case[6].parse::<i64>().unwrap(),"{key:?}");
        assert_eq!(scene.trace.join(";"),case[7],"{key:?}");
    }
    #[test]
    #[ignore="uses the pinned Java block-column feature traces"]
    fn ready_mit_block_columns_match_original_read_and_write_traces(){
        let rows=std::fs::read_to_string(std::env::var_os("MC_BLOCK_COLUMN_ORACLE").unwrap()).unwrap();
        for row in rows.lines(){
            let fields:Vec<_>=row.split('\t').collect();
            let seed=fields[2].parse::<i64>().unwrap();
            match fields[1]{
                "legacy"=>check(&fields,Legacy48::new(seed)),
                "modern"=>check(&fields,WorldRandom::new(seed)),
                _=>panic!("Unknown oracle RNG {}",fields[1]),
            }
        }
        assert_eq!(rows.lines().count(),3528);
    }
}

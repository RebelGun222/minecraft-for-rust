//! Runtime-independent feature placement adapters and Java trace verification.
#![allow(dead_code)]
use crate::worldgen::horizon_worldgen_random::{InvalidBound,RandomSource};
#[path="../../vendor/horizon-block-pile/block_pile.rs"]
mod upstream;
#[allow(unused_imports)]
pub(crate) use upstream::BlockPileFeature;

/// All state IDs belong to one attached world. A rejected write leaves the
/// world unchanged; errors stop the feature rather than falling back.
pub(crate) trait FeatureWorld {
    type Error;
    fn min_y(&self)->i32;
    fn state_at(&mut self, p:[i32;3])->Result<u32,Self::Error>;
    fn is_empty(&mut self, p:[i32;3])->Result<bool,Self::Error>;
    fn supports_up(&mut self, p:[i32;3], state:u32)->Result<bool,Self::Error>;
    fn set_state(&mut self, p:[i32;3], state:u32, flags:i32)->Result<bool,Self::Error>;
}

#[derive(Clone,Debug)]
pub(crate) enum StateProvider {
    Fixed(u32),
    /// X, Y, Z states. Vanilla chooses a direction, then takes its axis.
    Axis([u32;3]),
    Weighted(Weights),
    RandomProperty{source:Box<StateProvider>,variants:Vec<(u32,Vec<u32>)>},
}
#[derive(Clone,Debug)]
pub(crate) struct Weights {
    entries:Vec<(u32,i32)>,
    total:i32,
}
impl StateProvider {
    pub(crate) fn weighted(entries:&[(u32,i32)])->Option<Self>{
        if entries.is_empty(){return None}
        let total=entries.iter().try_fold(0i32,|sum,&(_,weight)|{
            if weight<=0 {None}else{sum.checked_add(weight)}
        })?;
        Some(Self::Weighted(Weights{entries:entries.to_vec(),total}))
    }

    /// Chooses the source state first, then uniformly selects one of its property variants.
    pub(crate) fn random_property(source:Self,variants:Vec<(u32,Vec<u32>)>)->Option<Self>{
        if variants.is_empty() || variants.iter().any(|(_,v)|v.is_empty()||v.len()>i32::MAX as usize){
            return None;
        }
        let count=variants[0].1.len();
        if variants.iter().any(|(_,v)|v.len()!=count){return None}
        Some(Self::RandomProperty{source:Box::new(source),variants})
    }

    pub(crate) fn choose(&self, random:&mut impl RandomSource)->Result<u32,InvalidBound>{
        match self{
            Self::Fixed(state)=>Ok(*state),
            Self::Axis(states)=>{
                let axis=[1,1,2,2,0,0][random.next_int_bound(6)? as usize];
                Ok(states[axis])
            }
            Self::RandomProperty{source,variants}=>{
                let base=source.choose(random)?;
                let choices=&variants.iter().find(|(state,_)|*state==base).ok_or(InvalidBound)?.1;
                Ok(choices[random.next_int_bound(choices.len() as i32)? as usize])
            }
            Self::Weighted(weights)=>{
                let mut index=random.next_int_bound(weights.total)?;
                for &(state,weight) in &weights.entries{
                    if index<weight{return Ok(state)}
                    index-=weight;
                }
                Err(InvalidBound)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::worldgen::{Legacy48,WorldRandom,horizon_worldgen_random::RandomSource};
    use super::*;
    use std::{collections::HashMap,convert::Infallible};
    const STATES:[&str;15]=[
        "Block{minecraft:air}","Block{minecraft:stone}","Block{minecraft:dirt_path}","Block{minecraft:glass_pane}[east=false,north=false,south=false,waterlogged=false,west=false]",
        "Block{minecraft:hay_block}[axis=x]","Block{minecraft:hay_block}[axis=y]","Block{minecraft:hay_block}[axis=z]",
        "Block{minecraft:blue_ice}","Block{minecraft:packed_ice}","Block{minecraft:melon}",
        "Block{minecraft:pumpkin}","Block{minecraft:jack_o_lantern}[facing=north]","Block{minecraft:snow}[layers=1]",
        "Block{minecraft:cave_air}","Block{minecraft:void_air}",
    ];
    struct Scene<'a>{
        origin:[i32;3], mode:&'a str, changed:HashMap<[i32;3],u32>, trace:Vec<String>,
    }
    fn xyz(p:[i32;3])->String{format!("{},{},{}",p[0],p[1],p[2])}
    impl Scene<'_>{
        fn look(&self,p:[i32;3])->u32{
            if let Some(v)=self.changed.get(&p){return *v}
            let [x,y,z]=std::array::from_fn(|i|p[i]-self.origin[i]);
            if y < -1{return 1}
            if y == -1{return match self.mode{
                "unsupported"=>0,"path"=>2,"mixed"=>[1,2,0,3][(3*x+z).rem_euclid(4) as usize],
                _=>1,
            }}
            if self.mode=="blocked" && (x+y+z).rem_euclid(3)==0 {1}else{0}
        }
    }
    impl FeatureWorld for Scene<'_>{
        type Error=Infallible;
        fn min_y(&self)->i32{-64}
        fn state_at(&mut self,p:[i32;3])->Result<u32,Self::Error>{
            let v=self.look(p);
            self.trace.push(format!("G,{},{}",xyz(p),STATES[v as usize]));
            Ok(v)
        }
        fn is_empty(&mut self,p:[i32;3])->Result<bool,Self::Error>{
            let yes=matches!(self.look(p),0|13|14);
            self.trace.push(format!("E,{},{}",xyz(p),u8::from(yes)));
            Ok(yes)
        }
        fn supports_up(&mut self,_:[i32;3],state:u32)->Result<bool,Self::Error>{
            Ok(!matches!(state,0|2|3|12|13|14))
        }
        fn set_state(&mut self,p:[i32;3],state:u32,flags:i32)->Result<bool,Self::Error>{
            let yes=self.mode!="reject_writes" || (p[0]-self.origin[0]).rem_euclid(2)==0;
            if yes{self.changed.insert(p,state);}
            self.trace.push(format!("W,{},{flags},{},{}",xyz(p),u8::from(yes),STATES[state as usize]));
            Ok(yes)
        }
    }

    fn check<R:RandomSource>(case:&[&str],mut rng:R){
        let provider=match case[0]{
            "pile_hay"=>StateProvider::Axis([4,5,6]),
            "pile_ice"=>StateProvider::weighted(&[(7,1),(8,5)]).unwrap(),
            "pile_melon"=>StateProvider::Fixed(9),
            "pile_pumpkin"=>StateProvider::weighted(&[(10,19),(11,1)]).unwrap(),
            "pile_snow"=>StateProvider::Fixed(12),
            _=>panic!("Unknown oracle pile {}",case[0]),
        };
        let coords:Vec<_>=case[3].split(',').map(|s|s.parse::<i32>().unwrap()).collect();
        let origin=coords.try_into().unwrap();
        let mut scene=Scene{origin,mode:case[4],changed:HashMap::new(),trace:vec![]};
        let pile=BlockPileFeature::new(provider,2);
        let placed=pile.place(&mut scene,&mut rng,origin).unwrap();
        let key=&case[..5];
        assert_eq!(u8::from(placed).to_string(),case[5],"{key:?}");
        assert_eq!(rng.next_long(),case[6].parse::<i64>().unwrap(),"{key:?}");
        assert_eq!(scene.trace.join(";"),case[7],"{key:?}");
    }
    #[test]
    #[ignore="uses the pinned Java block-pile feature traces"]
    fn ready_mit_block_piles_match_original_read_and_write_traces(){
        let rows=std::fs::read_to_string(std::env::var_os("MC_BLOCK_PILE_ORACLE").unwrap()).unwrap();
        let mut count=0;
        for row in rows.lines(){
            let fields:Vec<_>=row.split('\t').collect();
            let seed=fields[2].parse::<i64>().unwrap();
            match fields[1]{
                "legacy"=>check(&fields,Legacy48::new(seed)),
                "modern"=>check(&fields,WorldRandom::new(seed)),
                _=>panic!("Unknown oracle RNG {}",fields[1]),
            }
            count+=1;
        }
        assert_eq!(count,2100);
    }
}

"""Compare exact pre-license MIT and final 26.4 Horizon sources locally.
No final-version code is copied into Atomic. Requires a local donor git repo
with both pinned commits, and rustc 2024 edition.
"""
import pathlib, subprocess, tempfile, sys
root=pathlib.Path(__file__).resolve().parents[2]
old="59dff1a36bb3a2308f120480e57a2e01c4ba1aae"
new="fdbb47cf967baeb810516332a19c79716f27cc39"
src="crates/horizon-world/src/"
repo=sys.argv[1]
def source(commit,file):
    return subprocess.check_output(["git","-C",repo,"show",commit+":"+src+file])
with tempfile.TemporaryDirectory() as d:
    d=pathlib.Path(d)
    for name in ("food","combat_rules"):
        vendored=(root/"third_party/horizon-vitals"/(name+".rs")).read_bytes()
        assert vendored==source(old,name+".rs"),name
        (d/(name+"_old.rs")).write_bytes(vendored)
        (d/(name+"_new.rs")).write_bytes(source(new,name+".rs"))
    program=r'''
#![allow(dead_code)]
mod food_old;
mod food_new;
mod combat_rules_old;
mod combat_rules_new;
struct Health(f32);
macro_rules! food_adapter {
 ($m:ident,$hurt:ident,$heal:ident) => {
  impl $m::FoodWorld for Health {
   type Error=();type Level=();
   fn level(&mut self,_:&mut $m::FoodData)->Result<(),()>{Ok(())}
   fn difficulty(&mut self,_:(),_:&mut $m::FoodData)->Result<$m::Difficulty,()>{Ok($m::Difficulty::Normal)}
   fn natural_regeneration(&mut self,_:(),_:&mut $m::FoodData)->Result<bool,()>{Ok(true)}
   fn $hurt(&mut self,_:&mut $m::FoodData)->Result<bool,()>{Ok(self.0>0. && self.0<20.)}
   fn $heal(&mut self,_:&mut $m::FoodData,n:f32)->Result<(),()>{self.0=(self.0+n).min(20.);Ok(())}
   fn health(&mut self,_:&mut $m::FoodData)->Result<f32,()>{Ok(self.0)}
   fn hurt_starvation(&mut self,_:(),_:&mut $m::FoodData,n:f32)->Result<(),()>{self.0=(self.0-n).max(0.);Ok(())}
  }
 }
}
food_adapter!(food_old,is_hurt,heal);
food_adapter!(food_new,can_heal_naturally,heal_naturally);
struct Armor;
impl combat_rules_old::ArmorWorld for Armor {
 type Error=();type Weapon=();type ServerLevel=();
 fn weapon(&mut self)->Result<Option<()>,()>{Ok(None)}
 fn server_level(&mut self)->Result<Option<()>,()>{Ok(None)}
 fn modify_armor_effectiveness(&mut self,_:(),_:(),e:f32)->Result<f32,()>{Ok(e)}
}
impl combat_rules_new::ArmorWorld for Armor {
 type Error=();type Weapon=();type ServerLevel=();
 fn weapon(&mut self)->Result<Option<()>,()>{Ok(None)}
 fn server_level(&mut self)->Result<Option<()>,()>{Ok(None)}
 fn modify_armor_effectiveness(&mut self,_:(),_:(),e:f32)->Result<f32,()>{Ok(e)}
 fn invalid_armor_clamp(&mut self)->(){}
}
fn main(){
 let mut count=0;
 for health in [1.,2.,10.,15.,19.,20.] {
  for food in [0,6,17,18,19,20] {
   for sat in [0.,1.,5.,20.] {
    let sat=f32::min(sat,food as f32);
    let mut a=food_old::FoodData{food,saturation:sat,exhaustion:0.,timer:0};
    let mut b=food_new::FoodData{food,saturation:sat,exhaustion:0.,timer:0};
    let (mut h,mut i)=(Health(health),Health(health));
    // 144 * 5000 = 720,000 ordinary finite normal ticks.
    for t in 0..5000 {
     if t%3==0 { a.add_exhaustion(0.05);b.add_exhaustion(0.05); }
     if t%11==0 { a.add_exhaustion(0.005);b.add_exhaustion(0.005); }
     if t%367==0 && a.food<20 {a.eat(4,0.3);b.eat(4,0.3);}
     if t%113==0 {h.0=(h.0-1.).max(1.);i.0=(i.0-1.).max(1.);}
     a.tick(&mut h).unwrap();b.tick(&mut i).unwrap();
     assert_eq!((a.food,a.saturation.to_bits(),a.exhaustion.to_bits(),a.timer,h.0.to_bits()),
       (b.food,b.saturation.to_bits(),b.exhaustion.to_bits(),b.timer,i.0.to_bits()));
     count+=1;
    }
   }
  }
 }
 let mut armor=0;
 for damage in 0..=40 {
  for protection in 0..=20 {
   for toughness in 0..=20 {
    let (d,p,t)=(damage as f32,protection as f32,toughness as f32);
    assert_eq!(combat_rules_old::after_armor(&mut Armor,d,p,t).unwrap().to_bits(),
     combat_rules_new::after_armor(&mut Armor,d,p,t).unwrap().to_bits());
    assert_eq!(combat_rules_old::after_magic(d,p).to_bits(),combat_rules_new::after_magic(d,p).to_bits());
    armor+=1;
   }
  }
 }
 println!("{count} finite normal FoodData ticks; {armor} armor/magic arithmetic pairs; no Java runtime comparison.");
}
'''
    (d/"compare.rs").write_text(program)
    exe=d/"compare"
    subprocess.run(["rustc","--edition=2024","-O",str(d/"compare.rs"),"-o",str(exe)],check=True)
    subprocess.run([str(exe)],check=True)

//! Ordinary streamed Survival's elapsed world-service clock.
use std::time::Duration;
const TICK_NS:u64=50_000_000;
// At most two seconds of continuously active elapsed time (40 ticks) may
// be serviced by a presented frame. A longer gap is treated as suspension,
// never queued for future frames or turned into retroactive offline ticks.
const SUSPEND_AFTER:Duration=Duration::from_secs(2);
#[derive(Default)]
pub(super) struct WorldClock { remainder_ns:u64 }
impl WorldClock {
    pub(super) fn elapsed(&mut self,elapsed:Duration,running:bool)->u16 {
        if !running || elapsed>SUSPEND_AFTER {return 0}
        let ns=elapsed.as_nanos() as u64;
        let total=self.remainder_ns+ns;
        self.remainder_ns=total%TICK_NS;
        (total/TICK_NS) as u16
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn ms(n:u64)->Duration{Duration::from_millis(n)}
    #[test]
    fn continuous_280ms_render_hitches_keep_exact_world_tps(){
        let mut c=WorldClock::default();
        let ticks=(0..350).map(|_|u64::from(c.elapsed(ms(280),true))).sum::<u64>()
            +u64::from(c.elapsed(ms(2000),true));
        assert_eq!(ticks,2000,"100 seconds of continuously active world at 20 Hz");
    }
    #[test]
    fn paused_and_suspended_elapsed_does_not_create_debt(){
        let mut c=WorldClock::default();
        assert_eq!(c.elapsed(ms(49),true),0);
        assert_eq!(c.elapsed(ms(700),false),0);
        assert_eq!(c.elapsed(ms(12_000),true),0);
        assert_eq!(c.elapsed(ms(1),true),1);
        assert_eq!(c.elapsed(ms(0),true),0);
    }
    #[test]
    fn fractional_frames_and_active_inventory_share_one_clock(){
        let mut c=WorldClock::default();
        assert_eq!(c.elapsed(ms(17),true),0);
        assert_eq!(c.elapsed(ms(33),true),1);
        assert_eq!(c.elapsed(ms(257),true),5);
        assert_eq!(c.elapsed(ms(43),true),1);
    }
}

#[cfg(test)]
mod service_tests {
    use super::*;
    use crate::{survival::{Survival,Drop},thermal264::{Thermal,Slot}};
    use serde_json::json;

    #[test]
    fn archived_windows_stock_produces_all_four_on_elapsed_clock(){
        // Real Windows CI 52143226577 armor-smelt-loaded.json snapshot;
        // four raw copper, exact three planks (one burning), 24 cook ticks.
        let furnace:Thermal=serde_json::from_value(json!({
            "version":"26.4","station":"furnace",
            "input":{"item":"minecraft:raw_copper","count":4,"wear":0},
            "fuel":{"item":"minecraft:oak_planks","count":2,"wear":0},
            "output":null,"lit":277,"lit_total":300,
            "speed":1,"cook":24,"cook_total":200,"used":[]
        })).unwrap();
        let mut s=Survival::new();let cell=[-14,-6,-13];
        s.thermal.insert(cell,furnace);
        let mut c=WorldClock::default();
        let mut made=0;
        for _ in 0..350 {
            made+=s.tick_thermal(c.elapsed(Duration::from_millis(280),true));
        }
        made+=s.tick_thermal(c.elapsed(Duration::from_secs(2),true));
        assert_eq!(made,4);
        assert_eq!(s.thermal[&cell].stack(Slot::Output).unwrap().count,4);
        assert!(s.thermal[&cell].stack(Slot::Input).is_none());
    }

    #[test]
    fn same_elapsed_batches_match_actual_vitals_ticks_and_expire_drop(){
        use macroquad::prelude::{Vec3,vec3};
        // The real existing seed42 dry fall provides two identical nontrivial
        // vitals states. Advance one in elapsed batches, the other tickwise.
        let (world,mut batched)=Survival::for_exploration(42).unwrap();
        let (world2,mut stepped)=Survival::for_exploration(42).unwrap();
        let fall=|w:&crate::World,s:&mut Survival| {
            let mut p=crate::movement::Player::spawn(w);
            let (yaw,_)=crate::exploration264::opening_angles(w,p.eye());
            let right=vec3(yaw.sin(),0.,-yaw.cos()).cross(Vec3::Y);
            for _ in 0..74 {s.advance_vitals_player(&mut p,w,right,false,1./60.);}
            for _ in 0..100 {s.advance_vitals_player(&mut p,w,Vec3::ZERO,false,1./60.);}
        };
        fall(&world,&mut batched);fall(&world2,&mut stepped);
        assert_eq!(batched.vitals(),stepped.vitals());
        assert!((0.0..20.0).contains(&batched.vitals().unwrap().health));
        let mut c=WorldClock::default();
        let drop:Drop=serde_json::from_value(json!({"cell":[0,15,0],"item":"atomic:wood","age":5990})).unwrap();
        batched.drops.push(drop);
        for elapsed in [Duration::from_millis(280),Duration::from_millis(270)] {
            let n=c.elapsed(elapsed,true);
            batched.tick_vitals(n);
            for _ in 0..n {stepped.tick_vitals(1);}
            batched.advance_ground_drops([20.,20.,20.],n,1,false);
        }
        assert_eq!(batched.vitals(),stepped.vitals());
        assert!(batched.drops.is_empty(),"6000-tick ordinary expiry must run under frame hitches");
    }
}

//! Ordered native Jump edges on a known 20 Hz input-clock phase. This
//! phase is the backend's explicit window timestamp epoch, not a claim
//! that the Minecraft game's or Atomic physics execution tick has the
//! same absolute phase. Each actual edge is scheduled at the first input
//! tick at/after its timestamp, preserving order for coincident events.
use super::donor::FlightTap;
use macroquad::miniquad::timed_button::{Batch,Transition};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub(super) struct Decision {
    pub timestamp_ms:u32,
    pub event_tick:u64,
    pub input_tick:u64,
    pub ordinal:u64,
    pub toggled:bool,
    pub window:u8,
}
#[derive(Default)]
pub(super) struct NativeGesture {
    tap:FlightTap,
    epoch:Option<u32>,
    last_raw:u32,
    elapsed_ms:u64,
    last_input_tick:Option<u64>,
    ordinal:u64,
    held:bool,
}
impl NativeGesture {
    pub fn clear(&mut self){*self=Self::default();}
    // Natural landing expires the pending donor tap but preserves the
    // still-armed native clock and physical hold/release history.
    pub fn land(&mut self,held:bool){
        self.tap.reset();self.last_input_tick=None;self.held=held;
    }
    // Re-arm only after focus/menu/binding/overflow boundaries. Existing
    // physical hold is not a new edge; wait for an actual released sample.
    fn rearm(&mut self,epoch:u32,held:bool){
        self.clear();self.epoch=Some(epoch);self.last_raw=epoch;self.held=held;
    }
    fn transition(&mut self,t:Transition)->Result<Option<Decision>,()> {
        let delta=t.timestamp_ms.wrapping_sub(self.last_raw);
        // The Win32/X11 timestamp wraps at 2^32ms. Within a continuous
        // window session, an advance < half the range is unambiguous.
        // Out-of-order or >24-day discontinuities fail closed.
        if delta>=1<<31{return Err(());}
        self.elapsed_ms=self.elapsed_ms.checked_add(u64::from(delta)).ok_or(())?;
        self.last_raw=t.timestamp_ms;
        if !t.down {self.held=false;return Ok(None);}
        if t.repeat || self.held {return Ok(None);}
        self.held=true;
        let event_tick=self.elapsed_ms.div_ceil(50);
        // Distinct physical down/up/down may share the same timestamp or
        // input tick. Queue at most one real edge per logical tick, not
        // fake an extra elapsed OS tick or collapse the two transitions.
        let input_tick=self.last_input_tick.map_or(event_tick,|last|event_tick.max(last+1));
        if let Some(last)=self.last_input_tick {
            for _ in 0..(input_tick-last-1).min(7){self.tap.tick(false);}
        }
        let toggled=self.tap.tick(true);
        self.last_input_tick=Some(input_tick);self.ordinal+=1;
        Ok(Some(Decision{timestamp_ms:t.timestamp_ms,event_tick,input_tick,ordinal:self.ordinal,toggled,window:self.tap.window()}))
    }
    pub fn consume(&mut self,batch:Batch,held:bool)->Vec<Decision> {
        if batch.reset || self.epoch!=Some(batch.epoch_ms) {
            self.rearm(batch.epoch_ms,held);return Vec::new();
        }
        let mut decisions=Vec::new();
        for t in batch.transitions {
            match self.transition(t) {
                Ok(Some(edge))=>decisions.push(edge),
                Ok(None)=>{},
                Err(())=>{self.rearm(batch.epoch_ms,held);return Vec::new();}
            }
        }
        decisions
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn t(ms:u32,down:bool)->Transition{Transition{timestamp_ms:ms,down,repeat:false}}
    fn arm(epoch:u32,held:bool)->NativeGesture{
        let mut g=NativeGesture::default();
        assert!(g.consume(Batch{epoch_ms:epoch,reset:true,transitions:vec![]},held).is_empty());g
    }
    fn pair(epoch:u32,a:u32,b:u32)->Vec<Decision>{
        arm(epoch,false).consume(Batch{epoch_ms:epoch,reset:false,transitions:vec![t(a,true),t(a.wrapping_add(1),false),t(b,true),t(b.wrapping_add(1),false)]},false)
    }
    #[test]
    fn exact_phase_and_decrement_before_edge_window(){
        for (a,b,gap,expected) in [(1000,1300,6,true),(1000,1301,7,false),(1001,1302,6,true),
            (1049,1389,7,false),(1001,1350,6,true),(1001,1351,7,false),(1000,1350,7,false)] {
            let es=pair(1000,a,b);assert_eq!(es.len(),2);
            assert_eq!(es[1].input_tick-es[0].input_tick,gap,"phase {a},{b}");
            assert_eq!(es[1].toggled,expected,"phase {a},{b}");assert!(!es[0].toggled);
        }
    }
    #[test]
    fn distinct_same_timestamp_order_repeat_initial_hold_focus_and_rollover(){
        let epoch=1000;let mut g=arm(epoch,false);
        let got=g.consume(Batch{epoch_ms:epoch,reset:false,transitions:vec![t(1010,true),
            Transition{repeat:true,..t(1010,true)},t(1010,false),t(1010,true),t(1010,false)]},false);
        assert_eq!(got.len(),2);assert_eq!(got[0].event_tick,got[1].event_tick);
        assert_eq!((got[0].input_tick,got[1].input_tick),(1,2));assert!(got[1].toggled);
        let mut g=arm(epoch,true);
        assert!(g.consume(Batch{epoch_ms:epoch,reset:false,transitions:vec![t(1010,true)]},true).is_empty());
        let got=g.consume(Batch{epoch_ms:epoch,reset:false,transitions:vec![t(1020,false),t(1030,true)]},true);
        assert_eq!(got.len(),1);assert!(!got[0].toggled);
        assert!(g.consume(Batch{epoch_ms:epoch,reset:true,transitions:vec![t(1040,true)]},true).is_empty());
        let got=g.consume(Batch{epoch_ms:epoch,reset:false,transitions:vec![t(1050,false),t(1060,true)]},true);
        assert_eq!(got.len(),1);assert!(!got[0].toggled);
        let epoch=u32::MAX-20;let got=pair(epoch,epoch+5,epoch.wrapping_add(155));
        assert_eq!(got[1].input_tick-got[0].input_tick,3);assert!(got[1].toggled);
    }
    #[test]
    fn impossible_timestamp_order_fails_closed(){
        let epoch=1000;let mut g=arm(epoch,false);
        assert!(g.consume(Batch{epoch_ms:epoch,reset:false,transitions:vec![t(1050,true),t(1049,false)]},false).is_empty());
    }
}

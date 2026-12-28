//! Native, focused, application-window-only hold integration for two explicitly
//! selected actions. The render frame's end state is not its historical state.
use super::timed_button::Button;
use std::{cell::RefCell,time::Instant};

#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub struct Span { pub begin_ms:u32, pub end_ms:u32, pub axis:i8 }
#[derive(Clone,Debug)]
pub struct Frame { pub elapsed_ms:u32, pub spans:Vec<Span> }

#[derive(Default)]
struct AxisClock {
    keys:[Option<Button>;2], levels:[bool;2], events:Vec<(u32,usize,bool)>,
    previous:Option<u32>, lost:bool,
}
impl AxisClock {
    fn clear(&mut self) {*self=Self::default();}
    fn record(&mut self,b:Button,down:bool,repeat:bool,time:u32){
        if repeat || self.previous.is_none() || self.lost{return}
        for i in 0..2 {
            if self.keys[i]!=Some(b){continue}
            if self.events.len()==128{self.lost=true;self.events.clear();return}
            self.events.push((time,i,down));
        }
    }
    fn axis(&self)->i8 {self.levels[0] as i8-self.levels[1] as i8}
    fn take(&mut self,keys:[Option<Button>;2],mut now:u32)->Option<Frame>{
        // On X11 the server timestamp anchor is sampled asynchronously; never
        // close the frame before the last actual timestamp already delivered.
        if let Some(&(last,_,_))=self.events.last() {
            if (last.wrapping_sub(now) as i32)>0 {now=last;}
        }
        let start=self.previous.replace(now);
        if self.keys!=keys||start.is_none()||self.lost{
            self.keys=keys;self.levels=[false;2];self.events.clear();self.lost=false;return None
        }
        let start=start.unwrap();let duration=now.wrapping_sub(start);
        if duration>2000 {self.levels=[false;2];self.events.clear();return None}
        let mut spans=Vec::new();let mut at=0;
        for i in 0..self.events.len(){
            let (time,key,down)=self.events[i];
            // A delayed OS event must not invent motion in a frame that was
            // already simulated. Monotonic wrapping values also cover ~49.7d.
            let raw=time.wrapping_sub(start) as i32;
            let position=(raw.max(0) as u32).min(duration);
            if position<at{self.lost=true;break}
            if at<position{spans.push(Span{begin_ms:at,end_ms:position,axis:self.axis()});}
            self.levels[key]=down;at=position;
        }
        self.events.clear();
        if self.lost{self.levels=[false;2];self.lost=false;return None}
        if at<duration{spans.push(Span{begin_ms:at,end_ms:duration,axis:self.axis()});}
        Some(Frame{elapsed_ms:duration,spans})
    }
}
#[derive(Default)]
struct Window {epoch:Option<(u32,Instant)>,focus:bool,axes:AxisClock}
thread_local!{static WINDOW:RefCell<Window>=RefCell::new(Window::default());}
pub(crate) fn epoch(ms:u32){WINDOW.with(|s|{let mut s=s.borrow_mut();s.epoch=Some((ms,Instant::now()));s.axes.clear();})}
pub(crate) fn focus(on:bool){WINDOW.with(|s|{let mut s=s.borrow_mut();if s.focus!=on{s.focus=on;s.axes.clear();}})}
pub(crate) fn record(b:Button,down:bool,repeat:bool,ms:u32){WINDOW.with(|s|{let mut s=s.borrow_mut();if s.focus{s.axes.record(b,down,repeat,ms);}})}
pub(crate) fn disarm(){WINDOW.with(|s|s.borrow_mut().axes.clear())}
pub fn take(up:Option<Button>,down:Option<Button>)->Option<Frame>{
    WINDOW.with(|s|{
        let mut w=s.borrow_mut();let (ms,at)=w.epoch?;if !w.focus{return None}
        #[cfg(target_os="windows")]
        let now={let _=(ms,at);unsafe{winapi::um::sysinfoapi::GetTickCount()}};
        #[cfg(not(target_os="windows"))]
        let now=ms.wrapping_add(at.elapsed().as_millis() as u32);
        w.axes.take([up,down],now)
    })
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{KeyCode,MouseButton};
    fn keys()->[Option<Button>;2]{[Some(Button::Key(KeyCode::J)),Some(Button::Key(KeyCode::V))]}
    fn integral(f:&Frame)->i64 {f.spans.iter().map(|s|i64::from(s.axis)*i64::from(s.end_ms-s.begin_ms)).sum()}
    #[test] fn exact_complete_pulses_across_frame_schedules_both_signs_and_rollover(){
      for epoch in [0u32,0xfffffff0]{for key in 0..2{for sched in [vec![250],vec![8,16,24,40,120,250],vec![12,31,44,55,250]]{
        for len in [1u32,20,31,62,70,120,140]{let mut c=AxisClock::default();assert!(c.take(keys(),epoch).is_none());
          let mut events=vec![(11,true),(11+len,false)].into_iter().peekable();let mut sum=0;
          for &now in &sched{while events.peek().is_some_and(|e|e.0<=now){let(t,down)=events.next().unwrap();c.record(keys()[key].unwrap(),down,false,epoch.wrapping_add(t));}
            sum+=integral(&c.take(keys(),epoch.wrapping_add(now)).unwrap());}
          assert_eq!(sum,(if key==0{1}else{-1})*i64::from(len));}
      }}}
    }
    #[test] fn overlaps_cancel_simultaneous_rebind_and_expire(){
      let mut c=AxisClock::default();c.take(keys(),10);let [u,d]=keys().map(Option::unwrap);
      c.record(u,true,false,20);c.record(d,true,false,25);c.record(u,true,true,26);c.record(u,false,false,40);c.record(d,false,false,50);
      assert_eq!(integral(&c.take(keys(),70).unwrap()),-5);
      c.record(u,true,false,75);assert!(c.take([Some(Button::Mouse(MouseButton::Left)),Some(d)],100).is_none());
      assert_eq!(integral(&c.take([Some(Button::Mouse(MouseButton::Left)),Some(d)],125).unwrap()),0);
      c.take(keys(),150);c.record(d,true,false,155);assert!(c.take(keys(),5000).is_none());assert_eq!(integral(&c.take(keys(),5010).unwrap()),0);
    }
    #[test] fn overflow_and_disarming_cannot_replay_keys(){
      let mut c=AxisClock::default();c.take(keys(),0);let up=keys()[0].unwrap();
      for i in 0..132{c.record(up,i%2==0,false,i as u32);}
      assert!(c.take(keys(),200).is_none());assert_eq!(integral(&c.take(keys(),240).unwrap()),0);
      c.record(up,true,false,245);c.clear();assert!(c.take(keys(),260).is_none());assert_eq!(integral(&c.take(keys(),290).unwrap()),0);
    }
}

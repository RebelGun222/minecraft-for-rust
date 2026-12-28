//! Atomic scoped native timestamp adapter. Only the application's explicitly
//! selected button is observed, only while this own window has focus. This
//! is not a global input hook. Native timestamps are unsigned milliseconds,
//! the same source as the backend's explicit epoch; no render-arrival time
//! is substituted for a missing timestamp.
use crate::{KeyCode, MouseButton};
use std::cell::RefCell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button { Key(KeyCode), Mouse(MouseButton) }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Transition {
    pub down: bool,
    pub repeat: bool,
    pub timestamp_ms: u32,
}
#[derive(Debug, Default)]
pub struct Batch {
    pub epoch_ms: u32,
    pub reset: bool,
    pub transitions: Vec<Transition>,
}
#[derive(Default)]
struct State {
    epoch: Option<u32>,
    focused: bool,
    selected: Option<Button>,
    reset: bool,
    transitions: Vec<Transition>,
}
thread_local! { static STATE: RefCell<State> = RefCell::new(State::default()); }
const MAX_TRANSITIONS: usize = 64;

pub(crate) fn backend_epoch(epoch_ms:u32) {
    crate::timed_vertical::epoch(epoch_ms);
    STATE.with(|s| {
        let mut s=s.borrow_mut();
        s.epoch=Some(epoch_ms);s.transitions.clear();s.reset=true;
    });
}
pub(crate) fn backend_focus(focused:bool) {
    crate::timed_vertical::focus(focused);
    STATE.with(|s| {
        let mut s=s.borrow_mut();
        if s.focused!=focused {
            s.focused=focused;s.transitions.clear();s.reset=true;
        }
    });
}
pub(crate) fn record(button:Button,down:bool,repeat:bool,timestamp_ms:u32) {
    crate::timed_vertical::record(button,down,repeat,timestamp_ms);
    STATE.with(|s| {
        let mut s=s.borrow_mut();
        if !s.focused || s.epoch.is_none() || s.selected!=Some(button) {return;}
        if s.transitions.len()==MAX_TRANSITIONS {
            // Never carry an ambiguous partial gesture through overflow.
            s.selected=None;s.transitions.clear();s.reset=true;return;
        }
        s.transitions.push(Transition{down,repeat,timestamp_ms});
    });
}
/// The game calls this only for the remapped Jump in active Creative. A
/// changed/cleared selection drops any pending input and invalidates gesture
/// history. Unsupported native backends return None, never fabricated time.
pub fn take(selected:Option<Button>) -> Option<Batch> {
    STATE.with(|s| {
        let mut s=s.borrow_mut();
        let epoch_ms=s.epoch?;
        if s.selected!=selected {
            s.selected=selected;s.transitions.clear();s.reset=true;
        }
        Some(Batch{epoch_ms,reset:std::mem::take(&mut s.reset),transitions:std::mem::take(&mut s.transitions)})
    })
}
pub fn disarm() {crate::timed_vertical::disarm();let _=take(None);}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_only_focused_order_overflow_and_rearm() {
        let j=Button::Key(KeyCode::J);
        backend_epoch(100);backend_focus(true);assert!(take(Some(j)).unwrap().reset);
        record(Button::Key(KeyCode::P),true,false,110);
        record(j,true,false,120);record(j,false,false,123);record(j,true,false,132);
        let b=take(Some(j)).unwrap();assert_eq!(b.transitions.iter().map(|t|(t.down,t.timestamp_ms)).collect::<Vec<_>>(),[(true,120),(false,123),(true,132)]);
        backend_focus(false);record(j,true,false,140);assert!(take(Some(j)).unwrap().transitions.is_empty());
        backend_focus(true);assert!(take(Some(j)).unwrap().reset);
        for _ in 0..=MAX_TRANSITIONS{record(j,true,true,150);}
        let b=take(Some(j)).unwrap();assert!(b.reset&&b.transitions.is_empty());
        record(j,true,false,200);assert_eq!(take(Some(j)).unwrap().transitions.len(),1);
        record(j,false,false,210);disarm();assert!(take(Some(j)).unwrap().transitions.is_empty());
        let mouse=Button::Mouse(MouseButton::Middle);
        assert!(take(Some(mouse)).unwrap().reset);
        record(j,true,false,220);record(Button::Mouse(MouseButton::Left),true,false,220);
        record(mouse,true,false,221);record(mouse,false,false,222);
        let b=take(Some(mouse)).unwrap();
        assert_eq!(b.epoch_ms,100);
        assert_eq!(b.transitions.iter().map(|e|(e.down,e.timestamp_ms)).collect::<Vec<_>>(),[(true,221),(false,222)]);
    }
}

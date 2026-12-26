//! Opt-in read-only native witness of the real submitted container hit slots.
//! No new input affordances, visibility changes or inventory mutation.
use macroquad::prelude::*;
use serde_json::{Value, json};

pub(crate) struct Frame {
    screen: &'static str,
    mode: &'static str,
    russian: bool,
    controls: Vec<(usize, usize, Value)>,
    page: Option<(usize,usize)>,
}
impl Frame {
    pub(crate) fn new(screen: &'static str, mode: &'static str, russian: bool) -> Self {
        Self {screen, mode, russian, controls:Vec::new(), page:None}
    }
    pub(crate) fn page(&mut self, page:usize, count:usize) {self.page=Some((page,count));}
    /// Rank is canonical logical family order, not a claim about visual
    /// placement or drawing order. Rect is the exact drawn/hit rectangle.
    pub(crate) fn slot(&mut self,rank:usize,index:Option<usize>,family:&str,label:&str,
                       rect:Rect,detail:&str,selected:bool) {
        let id=match index {
            Some(i)=>format!("{}.{}.{}",self.screen,family,i),
            None=>format!("{}.{}",self.screen,family),
        };
        self.controls.push((rank,index.unwrap_or(0),json!({
            "id":id,"label":label,"enabled":true,"rect":[rect.x,rect.y,rect.w,rect.h],
            "detail":detail,"selected":selected,"kind":"logical_slot"
        })));
    }
    pub(crate) fn finish(mut self) -> Value {
        self.controls.sort_by_key(|(family,index,_)|(*family,*index));
        let mut context=json!({"origin":"world","mode":self.mode,"network":"offline"});
        if let Some((page,count))=self.page {context["page"]=json!(page);context["page_count"]=json!(count);}
        json!({
            "screen":self.screen,"language":if self.russian{"ru"}else{"en"},
            "context":context,"size":[screen_width(),screen_height()],
            "controls":self.controls.into_iter().map(|(_,_,control)|control).collect::<Vec<_>>()
        })
    }
}

/// Only invoke after next_frame().await, using the descriptor collected
/// while the actual slots were drawn. No stale previous open survives close.
pub(crate) fn publish(previous:&mut Option<Value>, frame:Option<Value>) {
    if *previous==frame {return;}
    if let Some(f)=&frame {eprintln!("Atomic container frame: {f}");}
    else if previous.is_some() {eprintln!("Atomic container closed");}
    *previous=frame;
}

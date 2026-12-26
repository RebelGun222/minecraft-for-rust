//! User-facing F3 diagnostics for the real current frame. No simulated
//! performance values, coordinate writes, or development menus.
use macroquad::prelude::*;
use crate::{Cell,World,ClientView};
pub(crate) fn draw(view:ClientView,font:Option<&Font>,world:&World,feet:Vec3,target:Option<Cell>,creative:bool,status:&str){
    let ru=view.russian&&font.is_some();
    let l=|en:&'static str,ru_text:&'static str|if ru{ru_text}else{en};
    let mut lines=vec![
        format!("Atomic 26.4 | {} FPS | {:.1} ms",get_fps(),get_frame_time()*1000.),
        format!("{}: {}",l("Mode","Режим"),if creative{l("Creative","Творческий")}else{l("Survival","Выживание")}),
        format!("XYZ: {:.2} / {:.2} / {:.2}",feet.x,feet.y,feet.z),
    ];
    if let Some(t)=world.terrain.as_ref(){lines.push(format!("{}: {}",l("Seed","Сид"),t.seed()));}
    if let Some(cell)=target{
        if let Some(b)=world.block_at(cell) {
            lines.push(format!("{}: {} [{}, {}, {}]",l("Target","Блок"),crate::ordinary_hud264::target_key(b),cell[0],cell[1],cell[2]));
        }
    }
    if !status.is_empty(){lines.push(status.into());}
    for (i,text) in lines.iter().enumerate(){
        let y=24.+i as f32*21.;
        let size=16;
        let width=measure_text(text,font,size,1.).width;
        let scale=((screen_width()-30.)/width.max(1.)).clamp(0.1,1.);
        draw_rectangle(8.,y-17.,width*scale+14.,22.,Color::from_rgba(12,12,19,190));
        draw_text_ex(text,15.,y,TextParams{font,font_size:size,font_scale:scale,color:WHITE,..Default::default()});
    }
}
pub(crate) fn notice(message:&str,russian:bool)->&'static str{
    // Normal play does not show debug receipts (ticks, tutorial commands,
    // item placement/pickup dumps). Preserve actionable error notices only.
    if message.starts_with("Save failed") {
        if russian{"Не удалось сохранить мир"}else{"Could not save the world"}
    }else if message.starts_with("Death recorded.") {
        if russian{"Возрождение недоступно в этом сохранении. Нажмите Esc."}else{"Respawn unavailable in this save. Press Esc."}
    }else{""}
}
#[cfg(test)]
#[test]
fn normal_notice_hides_debug_and_tutorial_but_preserves_save_failure(){
    for msg in ["Eating mushroom_stew: 3/32 ticks","Picked up 1","Atomic geology · seed 42","Edited; save from pause menu","View bobbing on"]{
        assert_eq!(notice(msg,false),"");assert_eq!(notice(msg,true),"");
    }
    assert_eq!(notice("Save failed: IO",true),"Не удалось сохранить мир");
}

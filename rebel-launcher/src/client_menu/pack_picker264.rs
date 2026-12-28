//! Shared in-game Title/Pause selector. Optional, local-only and staged until
//! Done. No upstream store/download button, imported art, or global preferences.
use super::{*,pack_choices264::Choices};
use atomic_client::resource_packs::selection264::{discover,MAX_ACTIVE};
fn row(id:&str,x:f32,y:f32,w:f32,h:f32,label:&str,action:Action)->Row{
 Row{place:Rect::new(x,y,w,h),label:model::Label::new("",""),action:Some(action),detail:String::new(),icon:None,enabled:true,
     id:id.into(),selected:false,custom_label:Some(label.into()),fov_value:None}
}
pub(super) fn rows(c:&Choices,l:Lang)->Vec<Row>{
 let mut out=vec![row("packs.search",130.,72.,220.,25.,if c.query.trim().is_empty(){l.text("Поиск...","Search...")}else{&c.query},Action::PackSearch)];
 for side in 0..2{
  let x=if side==0{30.}else{246.};
  for (slot,id) in c.visible(side).into_iter().enumerate(){
   let y=120.+slot as f32*31.;let name=c.name(side,id).unwrap();
   let mark=|which:&str|format!("packs.{}.{}.{}",if side==0{"available"}else{"selected"},id,which);
   let mut caption=row(&mark("name"),x+36.,y,165.,28.,name,Action::PackFocus(side,id));
   caption.selected=c.picked.as_ref().is_some_and(|(s,n)|*s==side && n==name);
   out.push(caption);
   if side==0{
    if c.chosen.len()<MAX_ACTIVE{out.push(row(&mark("add"),x,y,34.,28.,"▶",Action::PackOp(0,id,0)));}
   }else{
    out.push(row(&mark("remove"),x,y,16.,28.,"◀",Action::PackOp(1,id,0)));
    if id>0{out.push(row(&mark("up"),x+17.,y,17.,14.,"▲",Action::PackOp(1,id,-1)));}
    if id+1<c.chosen.len(){out.push(row(&mark("down"),x+17.,y+14.5,17.,13.5,"▼",Action::PackOp(1,id,1)));}
   }
  }
 }
 out.push(row("packs.folder",36.,299.,200.,30.,l.text("Папка с наборами","Open Pack Folder"),Action::OpenPackFolder));
 out.push(row("packs.done",244.,299.,200.,30.,l.text("Готово","Done"),Action::Back));out
}
fn directory(panel:&PackPanel)->std::io::Result<Vec<String>>{Ok(discover(&panel.dir)?.into_iter().map(|e|e.name).collect())}
fn chosen(panel:&PackPanel)->std::io::Result<Vec<String>>{
 Ok(panel.read_choice()?.unwrap_or_else(||panel.pack.name.clone().into_iter().collect()))
}
pub(super) async fn screen(fonts:&Fonts,prefs:Options,panel:&mut PackPanel,paused:bool){
 // Keyboard characters accumulated in the game (e.g. inventory or a rebound
 // key) belong to the previous input context, not this new search field.
 // Only text is discarded: mouse, held keys and new post-opening text still work.
 macroquad::input::clear_input_queue();
 let l=prefs.lang;panel.refresh();let list=directory(panel);let initial=chosen(panel);
 let readable=list.is_ok()&&initial.is_ok();
 let mut note=if !readable{l.text("Не удалось прочитать список. Исходные файлы не изменены.","Cannot read the pack list. Original files were not changed.").into()}
 else if paused{l.text("Изменения применятся при следующем открытии мира.","Changes apply the next time the world opens.").into()}else{String::new()};
 let initial=initial.unwrap_or_default();let mut c=Choices::new(list.unwrap_or_default(),initial.clone());
 let mut input=Input{focus:Some(0),..Default::default()};
 let mut edit=TextEdit{field:Field::Search,replace:false};
 let mut next_scan=get_time()+1.;theme::reset_probe();
 if std::env::var("ATOMIC_GUI_PROBE").as_deref()==Ok("1"){eprintln!("Atomic client {} screen: Packs",if paused{"pause"}else{"menu"});}
 next_frame().await;
 loop{
  let layout=Layout::new(screen_width(),screen_height(),prefs.scale);
  if get_time()>=next_scan{next_scan=get_time()+1.;if let Ok(current)=directory(panel) && current!=c.available{c.available=current;input=Input{focus:Some(0),..Default::default()};}}
  let ctrl=is_key_down(KeyCode::LeftControl)||is_key_down(KeyCode::RightControl);
  let searching=input.focus==Some(0);
  let picked_key=c.picked.clone();
  let texts=std::iter::from_fn(get_char_pressed).collect::<Vec<_>>();
  if searching{
   let before=c.query.clone();
   edit.apply(&mut c.query,texts,ctrl&&is_key_pressed(KeyCode::A),is_key_pressed(KeyCode::Backspace));
   if c.query!=before{c.offsets=[0,0];}
  }
  let mouse=Vec2::from(mouse_position());let wheel=mouse_wheel().1;
  if wheel!=0.{for(side,x)in [(0,30.),(1,246.)]{if layout.rect(Rect::new(x,115.,202.,166.)).contains(mouse){c.scroll(side,if wheel>0.{-1}else{1});input.arm=None;}}}
  let cols=rows(&c,l);let focus_old=input.focus.and_then(|i|cols.get(i)).and_then(|r|r.action);
  let (vis,mut action)=input.frame(&cols,&layout,true);
  // A Space in the search textbox is text, never an activation. Enter on the
  // row's name transfers it; the small arrow zones also work with the mouse.
  if searching && is_key_pressed(KeyCode::Space){action=None;}
  if let Some(Action::PackFocus(side,id))=focus_old{
   if (side==0&&is_key_pressed(KeyCode::Right))||(side==1&&is_key_pressed(KeyCode::Left))||is_key_pressed(KeyCode::Enter)||is_key_pressed(KeyCode::Space){
      action=Some(Action::PackOp(side,id,0));
   }else if side==1&&ctrl{
      if is_key_pressed(KeyCode::Up){action=Some(Action::PackOp(side,id,-1));}
      if is_key_pressed(KeyCode::Down){action=Some(Action::PackOp(side,id,1));}
   }
  }
  let cancel=is_key_pressed(KeyCode::Escape);
  theme::render(fonts,&layout,Page::Packs,l,&cols,vis,&note);
  theme::pack_columns264(fonts,&layout,l);next_frame().await;theme::publish_probe();
  if cancel{return}
  match action{
   Some(Action::Back)=>{
    if c.chosen==initial{return}
    if readable && panel.apply_choice(&c.chosen).is_ok(){return}
    note=l.text("Не удалось применить выбранные наборы. Предыдущий выбор сохранён.","Could not apply selected packs. Previous selection retained.").into();
   }
   Some(Action::OpenPackFolder)=>{if panel.reveal().is_err(){note=l.text("Не удалось открыть папку.","Could not open folder.").into();}}
   Some(Action::PackSearch)=>{input.focus=Some(0);}
   Some(Action::PackFocus(side,id))=>{if let Some(n)=c.name(side,id){c.picked=Some((side,n.into()));}}
   Some(Action::PackOp(side,id,which))=>{
    if c.op(side,id,which){
     let after=rows(&c,l);input=Input::default();
     if let Some((s,n))=c.picked.as_ref(){
      input.focus=after.iter().position(|r|matches!(r.action,Some(Action::PackFocus(s2,id2)) if s2==*s&&c.name(s2,id2)==Some(n.as_str())));
     }
    }else{c.picked=picked_key;}
   }
   _=>{}
  }
 }
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn pack_controls_stay_inside_two_columns_and_hit_the_correct_action(){
  let mut c=Choices::new(vec!["A.zip".into(),"B".into(),"C".into()],vec!["A.zip".into(),"C".into()]);
  c.picked=Some((1,"C".into()));let list=rows(&c,Lang::Ru);
  for (w,h) in [(640.,360.),(1280.,720.),(1920.,1080.)]{for scale in model::MENU_SCALES{
   let layout=Layout::new(w,h,scale);for(i,r)in list.iter().enumerate(){
    let rect=layout.rect(r.place);assert!(rect.x>=0.&&rect.y>=0.&&rect.right()<=w&&rect.bottom()<=h);
    assert_eq!(model::release_action(&list,&layout,Some(i),rect.center()),r.action);
    assert!(!list.iter().skip(i+1).any(|s|s.place.overlaps(&r.place)));
   }
  }}
  assert!(list.iter().any(|r|r.id=="packs.available.1.add"));assert!(list.iter().any(|r|r.id=="packs.selected.1.up"));
  assert!(!list.iter().any(|r|r.id=="packs.selected.0.up"||r.id=="packs.selected.1.down"));assert!(list.iter().find(|r|r.id=="packs.selected.1.name").unwrap().selected);
  assert_eq!(list.iter().rev().take(2).map(|r|r.id.as_str()).collect::<Vec<_>>(),["packs.done","packs.folder"]);
 }
}

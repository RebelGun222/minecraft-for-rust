#![cfg(feature="candidate-pack-stack264")]
#![allow(dead_code)]
#[path="../src/client_menu/model.rs"] mod model;
#[path="../src/client_menu/store.rs"] mod store;
#[path="../src/client_menu/pack_panel.rs"] mod pack_panel;
use atomic_client::{resource_packs::Key, render_assets::{block_pixels,Source}};
use pack_panel::PackPanel; use std::{fs,path::Path};
fn fixture(root:&Path,name:&str,r:u8){
 let path=root.join(name);let leaf=path.join("assets/minecraft/textures/block");
 fs::create_dir_all(&leaf).unwrap();
 fs::write(path.join("pack.mcmeta"),r#"{"pack":{"description":"synthetic verification","min_format":[104,0],"max_format":[104,0]}}"#).unwrap();
 image::RgbaImage::from_pixel(32,32,image::Rgba([r,54,23,255])).save(leaf.join("coal_ore.png")).unwrap();
}
#[test]
fn explicit_order_reaches_renderer_and_persists_without_touching_source_files(){
 let tmp=tempfile::tempdir().unwrap();let dir=tmp.path().join("resourcepacks");let own=tmp.path().join("own");
 let mut panel=PackPanel::load(dir.clone());fixture(&dir,"Берёза",113);fixture(&dir,"Fallback",29);
 assert!(panel.read_choice().unwrap().is_none());assert!(!tmp.path().join("client-resource-packs.json").exists());
 let tree=dir.join("Берёза/assets/minecraft/textures/block/coal_ore.png");let original=fs::read(&tree).unwrap();
 for names in [vec!["Берёза".to_owned(),"Fallback".to_owned()],vec!["Fallback".to_owned(),"Берёза".to_owned()]]{
  panel.apply_choice(&names).unwrap();let res=PackPanel::load(dir.clone());assert_eq!(res.read_choice().unwrap().as_ref(),Some(&names));
  let p=block_pixels(&res.art(own.clone()),None,Key::CoalOre);assert_eq!(p.source,Source::LocalPack);assert_eq!(p.rgba.get_pixel(4,4).0[0],if names[0]=="Берёза"{113}else{29});
 }
 panel.apply_choice(&[]).unwrap();let res=PackPanel::load(dir.clone());assert_eq!(res.read_choice().unwrap(),Some(vec![]));assert!(res.pack.image(Key::CoalOre).is_none());
 assert_eq!(fs::read(tree).unwrap(),original);
}
#[test]
fn not_a_valid_pack_or_a_future_settings_document_never_replaces_valid_bytes(){
 let tmp=tempfile::tempdir().unwrap();let dir=tmp.path().join("resourcepacks");let mut p=PackPanel::load(dir.clone());
 fixture(&dir,"Good",1);p.apply_choice(&["Good".to_owned()]).unwrap();let file=tmp.path().join("client-resource-packs.json");let original=fs::read(&file).unwrap();
 for cases in [vec!["missing".into()],vec!["../Good".into()],vec!["Good".into(),"Good".into()]]{
  assert!(p.apply_choice(&cases).is_err());assert_eq!(fs::read(&file).unwrap(),original);
  assert_eq!(p.pack.image(Key::CoalOre).unwrap().get_pixel(3,3).0[0],1);
 }
 for wrong in [r#"{"version":99,"topFirst":[]}"#,r#"{"version":1,"topFirst":[9]}"#,r#"{"version":1,"topFirst":[],"foreign":true}"#,"{bad"]{
  fs::write(&file,wrong).unwrap();let p=PackPanel::load(dir.clone());assert!(p.read_choice().is_err());assert_eq!(fs::read_to_string(&file).unwrap(),wrong);
  let mut p=p;assert!(p.apply_choice(&[]).is_err());assert_eq!(fs::read_to_string(&file).unwrap(),wrong);
 }
}

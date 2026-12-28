#![allow(dead_code)]
#![cfg(feature="candidate-menu-slider264")]
#[path="../src/client_menu/model.rs"] mod model;
#[path="../src/client_menu/store.rs"] mod store;
use model::*;
use macroquad::prelude::*;
#[test]
fn eighty_increments_are_reachable_across_scales_and_legacy_options_are_not_silently_reinterpreted(){
  for k in [0.65f32,1.,1.95] {
    let r=Rect::new(100.,50.,180.*k,22.*k);
    assert_eq!(fov_at_x264(r,k,-100.),30);assert_eq!(fov_at_x264(r,k,1500.),110);
    for fov in 30..=110{assert_eq!(fov_at_x264(r,k,fov_handle_x264(r,k,fov)),fov);}
  }
  let dir=tempfile::tempdir().unwrap();let p=dir.path().join("prefs.json");
  let legacy=r#"{"version":2,"language":"ru","fov":45,"menuScale":100,"viewBobbing":false}"#;
  std::fs::write(&p,legacy).unwrap();assert_eq!(store::read_options(&p).unwrap().fov,45);
  assert_eq!(std::fs::read_to_string(&p).unwrap(),legacy);
  let mut prefs=store::read_options(&p).unwrap();
  for fov in 30..=110{prefs.fov=fov;store::write_options(&p,prefs).unwrap();assert_eq!(store::read_options(&p).unwrap(),prefs);}
  for invalid in [0,29,111,65535] {prefs.fov=invalid;let old=std::fs::read(&p).unwrap();assert!(store::write_options(&p,prefs).is_err());assert_eq!(std::fs::read(&p).unwrap(),old);}
  let bad=legacy.replace("45","31");std::fs::write(&p,&bad).unwrap();assert!(store::read_options(&p).is_err());assert_eq!(std::fs::read_to_string(&p).unwrap(),bad);
}

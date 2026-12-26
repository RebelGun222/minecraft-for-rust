//! Never included in an end-user build. Usage: cargo run --example motion_capture --features motion-evidence -- TARGET
fn main(){
    use macroquad::prelude::*;
    let out=std::env::args_os().nth(1).expect("empty output directory required");
    macroquad::Window::from_config(Conf{window_title:"Atomic Motion Evidence".into(),window_width:640,window_height:360,high_dpi:false,window_resizable:false,..Default::default()},async move {
        atomic_client::capture_motion_evidence(std::path::Path::new(&out)).await.expect("native captures");
    });
}

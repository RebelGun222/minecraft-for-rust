// Developer tool: fixed landscape-only render, actual game terrain and materials.
fn main(){
    use macroquad::prelude::*;
    let dest=std::env::args_os().nth(1).expect("supply a disposable output folder");
    macroquad::Window::from_config(Conf{window_title:"Atomic original landscape capture".into(),window_width:640,window_height:640,window_resizable:false,high_dpi:false,..Default::default()},async move {
        atomic_client::capture_title_landscape(std::path::Path::new(&dest)).await.expect("landscape pixels");
    });
}

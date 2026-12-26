//! Minimal in-client navigation; launcher profile settings are not game controls.
use macroquad::prelude::*;
#[path = "menu_debug264.rs"]
pub(crate) mod debug;

pub enum ReturnChoice {
    Stay,
    Save,
    Leave,
}

pub(crate) async fn ask_return(view: ClientView) -> ReturnChoice {
    if let Some(menu) = view.pause_menu {
        return menu(view).await;
    }
    // The Escape that opened the dialog cannot cancel it in the same frame.
    next_frame().await;
    loop {
        set_default_camera();
        clear_background(Color::from_rgba(19, 22, 32, 255));
        let m = screen_width() / 2.;
        let y = (screen_height() * 0.32).max(15.);
        draw_text("Game Menu", m - 72., y, 26., WHITE);
        let p = Vec2::from(mouse_position());
        let click = is_mouse_button_pressed(MouseButton::Left);
        for (i, (label, key, answer)) in [
            ("Back to Game", KeyCode::Escape, ReturnChoice::Stay),
            ("Save and Quit to Title", KeyCode::Unknown, ReturnChoice::Save),
        ]
        .into_iter()
        .enumerate()
        {
            let rect = Rect::new(m - 139., y + 52. + 43. * i as f32, 278., 36.);
            let hover = rect.contains(p);
            draw_rectangle(
                rect.x,
                rect.y,
                rect.w,
                rect.h,
                if hover {
                    Color::from_rgba(56, 74, 96, 255)
                } else {
                    Color::from_rgba(34, 42, 58, 255)
                },
            );
            draw_text(label, rect.x + 10., rect.y + 23., 18., WHITE);
            if (key!=KeyCode::Unknown && is_key_pressed(key)) || click && hover {
                next_frame().await;
                return answer;
            }
        }
        next_frame().await;
    }
}

#[derive(Clone, Copy)]
pub struct ClientView {
    pub fov_degrees: u16,
    pub russian: bool,
    pub menu_scale: u16,
    pub view_bobbing: bool,
    /// Optional host-owned settings reader, invoked once when a pause returns.
    pub refresh_after_pause: Option<fn(Self) -> Self>,
    pub pause_menu:
        Option<fn(Self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ReturnChoice>>>>,
}
impl Default for ClientView {
    fn default() -> Self {
        Self {
            fov_degrees: 70,
            russian: false,
            menu_scale: 100,
            view_bobbing: true,
            refresh_after_pause: None,
            pause_menu: None,
        }
    }
}
impl ClientView {
    pub(crate) fn resumed(self) -> Self {
        self.refresh_after_pause.map_or(self, |refresh| refresh(self))
    }

    /// A legacy-only F7 action must not steal the player's ordinary binding.
    pub(crate) fn legacy_bobbing_shortcut(self, legacy: bool, binds:crate::controls264::Bindings) -> bool {
        legacy && self.pause_menu.is_none() && !crate::controls264::ACTIONS.iter().any(|(a,_)|
            binds.get(*a)==crate::controls264::Button::Key(KeyCode::F7))
    }

    /// Receipt after the frame which actually used this projection was presented.
    /// Restricted to native acceptance probes; no path/profile or game state changes.
    pub(crate) fn presented(self, mode: &str, camera: &Camera3D, russian: bool, actual_bobbing:bool, previous: &mut Option<(bool,u16,u16,bool)>) {
        let now = (russian,camera.fovy.to_degrees().round() as u16,self.menu_scale,actual_bobbing);
        if *previous != Some(now) {
            *previous = Some(now);
            eprintln!("Atomic world view presented: mode={mode} language={} fov={} menu_scale={} view_bobbing={}",
                if russian {"ru"} else {"en"},now.1,now.2,now.3);
        }
    }

    pub fn camera(self, eye: Vec3, look: Vec3) -> Camera3D {
        Camera3D {
            position: eye,
            target: eye + look,
            up: Vec3::Y,
            fovy: f32::from(self.fov_degrees.clamp(30, 110)).to_radians(),
            ..Default::default()
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumed_view_uses_only_the_host_current_preferences() {
        let old = ClientView::default();
        assert_eq!(old.resumed().fov_degrees,70);
        let refresh = ClientView { refresh_after_pause:Some(|mut v| {
            v.fov_degrees=100; v.russian=true; v.menu_scale=115; v.view_bobbing=false; v
        }), ..old };
        let resumed=refresh.resumed();
        assert_eq!((resumed.fov_degrees,resumed.russian,resumed.menu_scale,resumed.view_bobbing),(100,true,115,false));
        assert!((resumed.camera(Vec3::ZERO,Vec3::NEG_Z).fovy.to_degrees()-100.).abs()<0.001);
        assert_eq!((old.fov_degrees,old.russian,old.menu_scale,old.view_bobbing),(70,false,100,true));
    }
    #[test]
    fn ordinary_f7_is_never_a_hidden_view_action_and_legacy_binding_has_priority() {
        use crate::controls264::{Action,Bindings,Button};
        let defaults=crate::controls264::reference();
        assert_eq!(defaults.len(),64);
        assert!(!defaults.iter().any(|s|s.default==Some("key.keyboard.f7")||s.id.to_lowercase().contains("bobb")));
        let direct=ClientView::default();
        let mut binds=Bindings::default();
        assert!(!direct.legacy_bobbing_shortcut(false,binds));
        assert!(direct.legacy_bobbing_shortcut(true,binds));
        binds.set(Action::Jump,Button::Key(KeyCode::F7));
        assert!(!direct.legacy_bobbing_shortcut(true,binds));
        fn host_menu(_:ClientView)->std::pin::Pin<Box<dyn std::future::Future<Output=ReturnChoice>>>{
            Box::pin(async{ReturnChoice::Stay})
        }
        let ordinary=ClientView{pause_menu:Some(host_menu),..direct};
        assert!(!ordinary.legacy_bobbing_shortcut(true,Bindings::default()));
        assert!(!ordinary.legacy_bobbing_shortcut(false,binds));
    }

    #[test]
    fn player_view_fov_changes_projection_and_keeps_the_look_target() {
        let eye = Vec3::new(0., 2., 3.);
        let look = -Vec3::Z;
        let existing = ClientView::default().camera(eye, look);
        let wide = ClientView {
            fov_degrees: 100,
            ..ClientView::default()
        }
        .camera(eye, look);
        assert_eq!(existing.fovy, 70_f32.to_radians());
        assert_eq!(wide.fovy, 100_f32.to_radians());
        assert_eq!(existing.target, wide.target);
        let visible = Vec3::new(2., 2., -3.);
        let project = |camera: Camera3D| {
            Mat4::perspective_rh_gl(camera.fovy, 16. / 9., camera.z_near, camera.z_far)
                * Mat4::look_at_rh(camera.position, camera.target, camera.up)
        };
        assert!(
            project(existing).project_point3(visible).x.abs()
                > project(wide).project_point3(visible).x.abs()
        );
    }
}

//! Minimal in-client navigation; launcher profile settings are not game controls.
use macroquad::prelude::*;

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
        draw_text("Return to the game menu?", m - 147., y, 26., WHITE);
        draw_text(
            "Unsaved changes are lost only if you choose Leave.",
            m - 185.,
            y + 28.,
            17.,
            LIGHTGRAY,
        );
        let p = Vec2::from(mouse_position());
        let click = is_mouse_button_pressed(MouseButton::Left);
        for (i, (label, key, answer)) in [
            ("Keep playing [Esc]", KeyCode::Escape, ReturnChoice::Stay),
            (
                "Save and return [Enter]",
                KeyCode::Enter,
                ReturnChoice::Save,
            ),
            ("Leave without saving [Q]", KeyCode::Q, ReturnChoice::Leave),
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
            if is_key_pressed(key) || click && hover {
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
    pub pause_menu:
        Option<fn(Self) -> std::pin::Pin<Box<dyn std::future::Future<Output = ReturnChoice>>>>,
}
impl Default for ClientView {
    fn default() -> Self {
        Self {
            fov_degrees: 70,
            russian: false,
            menu_scale: 100,
            pause_menu: None,
        }
    }
}
impl ClientView {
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

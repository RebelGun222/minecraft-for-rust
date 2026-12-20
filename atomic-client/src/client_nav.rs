//! Minimal in-client navigation; launcher profile settings are not game controls.
use macroquad::prelude::*;

pub(crate) enum ReturnChoice {
    Stay,
    Save,
    Leave,
}

pub(crate) async fn ask_return() -> ReturnChoice {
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

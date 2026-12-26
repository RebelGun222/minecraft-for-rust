//! Existing ordinary capture transitions select the audited Win32 inset.
//! Native Miniquad owns clipping; Macroquad owns the unchanged raw look.
pub(crate) struct GameplayPointer {
    #[cfg(windows)]
    ordinary: bool,
}
impl GameplayPointer {
    pub(crate) fn new(ordinary: bool, grabbed: bool) -> Self {
        #[cfg(not(windows))]
        let _ = ordinary;
        let mut this = Self {
            #[cfg(windows)]
            ordinary,
        };
        this.set(grabbed);
        this
    }
    pub(crate) fn set(&mut self, grabbed: bool) {
        #[cfg(windows)]
        if self.ordinary && grabbed {
            macroquad::miniquad::window::set_cursor_grab_inset(true);
        }
        macroquad::input::set_cursor_grab(grabbed);
        #[cfg(windows)]
        if self.ordinary && !grabbed {
            // Release before resetting boundary preference: never expand a
            // still-captured world clip when entering a visible menu.
            macroquad::miniquad::window::set_cursor_grab_inset(false);
        }
        macroquad::input::show_mouse(!grabbed);
    }
}

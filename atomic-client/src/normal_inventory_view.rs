//! Mouse hit regions for the ordinary 36-slot inventory/real crafting grid.
use crate::normal_crafting::Slot;
use macroquad::prelude::{Rect, Vec2};

pub(crate) struct NormalLayout {
    pub panel: Rect,
    pub scale: f32,
    side: usize,
    armor: bool,
}
impl NormalLayout {
    pub(crate) fn new(w: f32, h: f32, side: usize, armor: bool) -> Self {
        let scale = ((w - 14.) / 320.).min((h - 14.) / 232.).clamp(0.01, 2.0);
        Self {
            panel: Rect::new(
                (w - 320. * scale) / 2.,
                (h - 232. * scale) / 2.,
                320. * scale,
                232. * scale,
            ),
            scale,
            side: side.clamp(2, 3),
            armor: armor && side == 2,
        }
    }
    fn slot(&self, x: f32, y: f32) -> Rect {
        Rect::new(
            self.panel.x + x * self.scale,
            self.panel.y + y * self.scale,
            24. * self.scale,
            24. * self.scale,
        )
    }
    pub fn slots(&self) -> Vec<(Slot, Rect)> {
        let grid = (0..self.side).flat_map(|y| {
            (0..self.side).map(move |x| {
                let start = if self.side == 2 { 119. } else { 93. };
                (
                    Slot::Ingredient(y * 3 + x),
                    self.slot(start + x as f32 * 26., 30. + y as f32 * 26.),
                )
            })
        });
        let bag = (0..27).map(|i| {
            (
                Slot::Bag(i),
                self.slot(29. + (i % 9) as f32 * 29., 118. + (i / 9) as f32 * 26.),
            )
        });
        let hot = (0..9).map(|i| (Slot::Hot(i), self.slot(29. + i as f32 * 29., 204.)));
        grid.chain(std::iter::once((Slot::Output, self.slot(210., 55.))))
            .chain(crate::armor264::BodySlot::ALL.into_iter().filter(|_|self.armor).map(|s| {
                let i=s.index(); (Slot::Armor(s),self.slot(248.+(i%2) as f32*33.,34.+(i/2) as f32*37.))
            }))
            .chain(bag)
            .chain(hot)
            .collect()
    }
    pub fn target(&self, point: Vec2) -> Option<Slot> {
        self.slots()
            .into_iter()
            .find(|(_, r)| r.contains(point))
            .map(|(slot, _)| slot)
    }
}

//! Mouse hit regions for the ordinary 36-slot inventory/real crafting grid.
use crate::{armor264::BodySlot, normal_crafting::Slot};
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
    // Reserved visual-only strip over the armor group, never an input target.
    pub fn armor_hint(&self, point: Vec2) -> Option<(BodySlot, Rect)> {
        let Slot::Armor(slot) = self.target(point)? else { return None };
        Some((slot, Rect::new(
            self.panel.x + 248. * self.scale,
            self.panel.y + 18. * self.scale,
            57. * self.scale,
            14. * self.scale,
        )))
    }
    pub fn target(&self, point: Vec2) -> Option<Slot> {
        self.slots()
            .into_iter()
            .find(|(_, r)| r.contains(point))
            .map(|(slot, _)| slot)
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn armor_hover_hint_stays_outside_every_hit_region_and_requires_armor() {
        for (w,h) in [(360.,280.),(800.,600.),(1280.,720.),(1920.,1080.)] {
            let layout = NormalLayout::new(w,h,2,true);
            let slots = layout.slots();
            for (s,r) in &slots {
                if let Slot::Armor(body) = s {
                    // Existing input coordinates consumed by native tests.
                    let i = body.index();
                    assert_eq!(*r, layout.slot(248.+(i%2) as f32*33.,34.+(i/2) as f32*37.));
                    assert_eq!(layout.target(r.center()), Some(*s));
                    let (which,hint) = layout.armor_hint(r.center()).unwrap();
                    assert_eq!(which,*body);
                    assert!(layout.panel.contains(hint.point()));
                    assert!(layout.panel.contains(hint.point()+hint.size()));
                    for (_,other) in &slots {
                        assert!(!hint.overlaps(other));
                    }
                    assert!(layout.target(hint.center()).is_none());
                    assert!(layout.armor_hint(hint.center()).is_none());
                } else {
                    assert!(layout.armor_hint(r.center()).is_none());
                }
            }
            for (side,armor) in [(2,false),(3,true)] {
                let absent = NormalLayout::new(w,h,side,armor);
                assert!(absent.slots().iter().all(|(s,r)| !matches!(s,Slot::Armor(_)) && absent.armor_hint(r.center()).is_none()));
            }
        }
    }
}

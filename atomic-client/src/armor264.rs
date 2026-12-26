//! Equipped inventory is separate from both the selected hotbar item and offhand.
//! Numeric facts are extracted by tools/atomic264_armor.py. The four occupied-slot
//! priority and unequip order adapt jtbirdsell/voxelcraft item.rs (MIT; THIRD-PARTY.txt).
use crate::{
    catalog::{Item, catalog},
    survival::Stack,
};
use serde::Deserialize;
use std::{collections::HashMap, sync::OnceLock};

pub(crate) type ArmorSlots = [Option<Stack>; 4];

#[derive(Debug, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub(crate) enum BodySlot {
    Head,
    Chest,
    Legs,
    Feet,
}
impl BodySlot {
    pub const ALL: [Self; 4] = [Self::Head, Self::Chest, Self::Legs, Self::Feet];
    pub fn index(self) -> usize {
        self as usize
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::Head => "Head",
            Self::Chest => "Chest",
            Self::Legs => "Legs",
            Self::Feet => "Feet",
        }
    }
}
#[derive(Clone, Copy)]
struct Piece {
    slot: BodySlot,
    points: u8,
    max_damage: u16,
}

fn pieces() -> &'static HashMap<Item, Piece> {
    static DATA: OnceLock<HashMap<Item, Piece>> = OnceLock::new();
    DATA.get_or_init(|| {
        let rows: Vec<(&str, BodySlot, u8, u16)> =
            serde_json::from_str(include_str!("../assets/armor-26.4.json"))
                .expect("26.4 armor rows");
        let mut table = HashMap::new();
        for (key, slot, points, max_damage) in rows {
            let item = catalog().item_from_java(key).expect("registered armor");
            let def = catalog().item(item);
            assert_eq!((def.stack_limit, def.durability), (1, max_damage));
            assert!(
                table
                    .insert(
                        item,
                        Piece {
                            slot,
                            points,
                            max_damage
                        }
                    )
                    .is_none()
            );
        }
        assert_eq!(table.len(), 16);
        table
    })
}
pub(crate) fn compatible_slot(stack: Stack) -> Option<BodySlot> {
    let piece = pieces().get(&stack.item)?;
    (stack.count == 1 && stack.wear < piece.max_damage).then_some(piece.slot)
}
pub(crate) fn empty(slots: &ArmorSlots) -> bool {
    slots.iter().all(Option::is_none)
}
pub(crate) fn valid(slots: &ArmorSlots) -> bool {
    BodySlot::ALL
        .iter()
        .all(|s| slots[s.index()].is_none_or(|v| compatible_slot(v) == Some(*s)))
}
pub(crate) fn points(slots: &ArmorSlots) -> u8 {
    slots
        .iter()
        .flatten()
        .filter_map(|s| pieces().get(&s.item))
        .map(|p| p.points)
        .sum()
}
#[cfg(test)]
#[path = "armor264_tests.rs"]
mod contract;

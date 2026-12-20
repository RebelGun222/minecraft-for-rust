//! First Atomic furnace slice. Its admitted slots are raw iron, coal and an iron output.
//! This deterministic core neither opens files nor advances when a world is closed.

use serde::{Deserialize, Serialize};

const LIMIT: u8 = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum FurnaceSlot {
    RawIron,
    Coal,
    Ingot,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct FurnaceRule {
    recipe_ticks: u16,
    fuel_ticks: u16,
}

impl FurnaceRule {
    pub fn new(recipe_ticks: u32, fuel_ticks: u32) -> Option<Self> {
        Some(Self {
            recipe_ticks: u16::try_from(recipe_ticks).ok().filter(|x| *x > 0)?,
            fuel_ticks: u16::try_from(fuel_ticks).ok().filter(|x| *x > 0)?,
        })
    }

    pub fn practice() -> Self {
        use crate::rules::{ProcessingRemainder, ProcessingStation, RuleSet};
        static RULE: std::sync::OnceLock<FurnaceRule> = std::sync::OnceLock::new();
        *RULE.get_or_init(|| {
            #[derive(Deserialize)]
            #[serde(deny_unknown_fields)]
            struct Fuel {
                schema: u8,
                target: String,
                station: String,
                item: String,
                burn_ticks: u32,
                speed_multiplier: f32,
            }
            let fuel: Fuel =
                serde_json::from_slice(include_bytes!("../assets/fuel-practice-26.3.json"))
                    .expect("checked Atomic fuel facts");
            assert!(
                fuel.schema == 1
                    && fuel.target == "26.3"
                    && fuel.station == "minecraft:furnace"
                    && fuel.item == "minecraft:coal"
                    && fuel.speed_multiplier == 1.0
            );
            let plan = RuleSet::embedded_processing()
                .processing(
                    "minecraft:iron_ingot_from_smelting_raw_iron",
                    ProcessingStation::Furnace,
                    "minecraft:raw_iron",
                )
                .expect("checked processing rule")
                .expect("checked plain iron recipe");
            assert!(
                plan.output.item == "minecraft:iron_ingot"
                    && plan.output.count == 1
                    && plan.remainder == ProcessingRemainder::None
            );
            Self::new(
                plan.recipe_ticks.expect("furnace requires time"),
                fuel.burn_ticks,
            )
            .expect("bounded verified processing facts")
        })
    }

    pub const fn recipe_ticks(self) -> u16 {
        self.recipe_ticks
    }

    pub const fn fuel_ticks(self) -> u16 {
        self.fuel_ticks
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Furnace {
    input: u8,
    fuel: u8,
    output: u8,
    burn: u16,
    cook: u16,
}

impl Furnace {
    pub const fn count(self, slot: FurnaceSlot) -> u8 {
        match slot {
            FurnaceSlot::RawIron => self.input,
            FurnaceSlot::Coal => self.fuel,
            FurnaceSlot::Ingot => self.output,
        }
    }

    pub const fn burn(self) -> u16 {
        self.burn
    }

    pub const fn cooking(self) -> u16 {
        self.cook
    }

    pub const fn has_items(self) -> bool {
        self.input != 0 || self.fuel != 0 || self.output != 0
    }

    pub fn valid(self, rule: FurnaceRule) -> bool {
        self.input <= LIMIT
            && self.fuel <= LIMIT
            && self.output <= LIMIT
            && self.burn <= rule.fuel_ticks()
            && self.cook < rule.recipe_ticks()
            && (!(self.input == 0 || self.output == LIMIT) || self.cook == 0)
    }

    /// Returns items left not accepted. The output slot is never insertable.
    pub fn add(&mut self, slot: FurnaceSlot, quantity: u8) -> u8 {
        let target = match slot {
            FurnaceSlot::RawIron => &mut self.input,
            FurnaceSlot::Coal => &mut self.fuel,
            FurnaceSlot::Ingot => return quantity,
        };
        let moved = quantity.min(LIMIT.saturating_sub(*target));
        *target += moved;
        quantity - moved
    }

    /// Returns extracted items. Removing the last ingredient stops current work.
    pub fn take(&mut self, slot: FurnaceSlot, quantity: u8) -> u8 {
        let source = match slot {
            FurnaceSlot::RawIron => &mut self.input,
            FurnaceSlot::Coal => &mut self.fuel,
            FurnaceSlot::Ingot => &mut self.output,
        };
        let moved = (*source).min(quantity);
        *source -= moved;
        if slot == FurnaceSlot::RawIron && *source == 0 {
            self.cook = 0;
        }
        moved
    }

    pub fn tick(&mut self, rule: FurnaceRule, ticks: u16) -> u8 {
        let mut produced = 0;
        for _ in 0..ticks {
            let ready = self.input > 0 && self.output < LIMIT;
            if self.burn == 0 && ready && self.fuel > 0 {
                self.fuel -= 1;
                self.burn = rule.fuel_ticks();
            }
            if self.burn > 0 {
                self.burn -= 1;
                if ready {
                    self.cook += 1;
                    if self.cook >= rule.recipe_ticks() {
                        self.cook = 0;
                        self.input -= 1;
                        self.output += 1;
                        produced += 1;
                    }
                } else {
                    self.cook = 0;
                }
            } else if ready {
                // In this slice the unlit, still-loaded furnace cools two
                // processing ticks per simulation tick; no real-time catch-up.
                self.cook = self.cook.saturating_sub(2);
            }
        }
        produced
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tune() -> FurnaceRule {
        FurnaceRule::new(4, 7).expect("short synthetic rule")
    }

    #[test]
    fn exact_last_cook_tick_consumes_one_input_and_leaves_existing_burn() {
        let rule = tune();
        let mut f = Furnace::default();
        assert_eq!(f.add(FurnaceSlot::RawIron, 2), 0);
        assert_eq!(f.add(FurnaceSlot::Coal, 1), 0);
        assert_eq!(f.tick(rule, 0), 0);
        assert_eq!(f.tick(rule, 3), 0);
        assert_eq!((f.input, f.fuel, f.output, f.burn, f.cook), (2, 0, 0, 4, 3));
        assert_eq!(f.tick(rule, 1), 1);
        assert_eq!((f.input, f.output, f.burn, f.cook), (1, 1, 3, 0));
        assert_eq!(f.tick(rule, 4), 0);
        assert_eq!((f.input, f.output, f.cook), (1, 1, 1));
    }

    #[test]
    fn empty_input_and_full_output_never_light_new_fuel() {
        let rule = tune();
        let mut f = Furnace::default();
        assert_eq!(f.add(FurnaceSlot::Coal, 3), 0);
        assert_eq!(f.tick(rule, 20), 0);
        assert_eq!(f.fuel, 3);
        assert_eq!(f.add(FurnaceSlot::RawIron, 70), 6);
        f.output = 64;
        assert_eq!(f.tick(rule, 20), 0);
        assert_eq!((f.input, f.fuel, f.output, f.burn), (64, 3, 64, 0));
        assert_eq!(f.take(FurnaceSlot::Ingot, 1), 1);
        assert_eq!(f.tick(rule, 4), 1);
        assert_eq!((f.input, f.fuel, f.output, f.burn), (63, 2, 64, 3));
        assert_eq!(f.tick(rule, 5), 0);
        assert_eq!((f.input, f.fuel, f.output, f.burn), (63, 2, 64, 0));
        assert_eq!(f.add(FurnaceSlot::Ingot, 1), 1);
    }

    #[test]
    fn remove_input_cancels_progress_and_save_round_trips_valid_slots() {
        let rule = tune();
        let mut f = Furnace::default();
        f.add(FurnaceSlot::RawIron, 1);
        f.add(FurnaceSlot::Coal, 1);
        f.tick(rule, 3);
        let copy: Furnace = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
        assert_eq!(copy, f);
        assert!(copy.valid(rule));
        assert_eq!(f.take(FurnaceSlot::RawIron, 1), 1);
        assert_eq!(f.cook, 0);
        assert_eq!(f.tick(rule, 2), 0);
        assert!(f.valid(rule));
        f.cook = rule.recipe_ticks();
        assert!(!f.valid(rule));
        assert!(FurnaceRule::new(0, 3).is_none());
        assert!(FurnaceRule::new(4, 0).is_none());
        assert!(FurnaceRule::new(u32::from(u16::MAX) + 1, 4).is_none());
    }
}

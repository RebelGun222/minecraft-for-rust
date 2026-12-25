//! Experimental mining arithmetic; not yet connected to the production controller.
//! Reference: https://minecraft.wiki/w/Breaking
#[derive(Default)]
pub struct MiningProgress { damage: f32 }
impl MiningProgress {
    pub fn reset(&mut self) { self.damage = 0.0; }
    pub fn tick(&mut self, hardness: f32, speed: f32, harvestable: bool, grounded: bool, submerged_without_affinity: bool) -> bool {
        if !hardness.is_finite() || hardness < 0.0 || !speed.is_finite() || speed <= 0.0 { return false; }
        if hardness == 0.0 { return true; }
        let mut speed = speed;
        if !grounded { speed /= 5.0; }
        if submerged_without_affinity { speed /= 5.0; }
        self.damage += speed / hardness / if harvestable { 30.0 } else { 100.0 };
        self.damage >= 1.0
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn airborne_progress_is_not_forbidden() {
        let mut p = MiningProgress::default();
        assert!(!p.tick(1.5, 2.0, true, false, false));
        assert!(p.damage > 0.0);
        let air = p.damage;
        p.reset();
        p.tick(1.5, 2.0, true, true, false);
        assert!((p.damage - air * 5.0).abs() < 1e-6);
    }
    #[test]
    fn unbreakable_stays_intact() {
        assert!(!MiningProgress::default().tick(-1.0, 12.0, true, true, false));
    }
}

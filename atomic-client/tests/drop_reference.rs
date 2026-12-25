// Provisional Java-style reference, not wired into production or saves.
// Validate constants and geometry against Java 26.4 before integration.
const LIFETIME: u32 = 6000;
const PICKUP_DELAY: u32 = 10;

#[derive(Clone, Copy)]
struct ItemClock { age: u32, delay: u32 }
impl ItemClock {
    fn tick(&mut self) {
        self.age = self.age.saturating_add(1);
        self.delay = self.delay.saturating_sub(1);
    }
    fn expired(self) -> bool { self.age >= LIFETIME }
    fn ready(self) -> bool { self.delay == 0 && !self.expired() }
}

fn overlaps(a: [[f64; 3]; 2], b: [[f64; 3]; 2]) -> bool {
    (0..3).all(|i| a[0][i] < b[1][i] && a[1][i] > b[0][i])
}

#[test]
fn pickup_delay_and_lifetime_are_independent() {
    let mut clock = ItemClock { age: 0, delay: PICKUP_DELAY };
    for _ in 0..9 { clock.tick(); }
    assert!(!clock.ready());
    clock.tick();
    assert!(clock.ready());
    for _ in 10..5999 { clock.tick(); }
    assert!(clock.ready());
    clock.tick();
    assert!(clock.expired());
    assert!(!clock.ready());
}

#[test]
fn candidate_pickup_uses_volume_not_cell_center_radius() {
    // Standing player, illustrative horizontal pickup expansion of one block.
    let player = [[-1.3, -0.5, -1.3], [1.3, 2.3, 1.3]];
    let item = |x: f64| [[x-0.125, 0.0, -0.125], [x+0.125, 0.25, 0.125]];
    assert!(overlaps(player, item(1.0)));
    assert!(!overlaps(player, item(3.0)));
    assert!(!overlaps(player, [[0.0, 3.0, 0.0], [0.25, 3.25, 0.25]]));
}

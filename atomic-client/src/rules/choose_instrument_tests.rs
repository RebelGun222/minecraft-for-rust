use super::*;

fn options() -> Vec<String> {
    (0..4)
        .map(|i| format!("minecraft:instrument_{i}"))
        .collect()
}
#[test]
fn selects_each_declared_variant_by_index_without_renaming_it() {
    let v = options();
    for x in 0..4 {
        let c = pick("minecraft:goat_horn", 1, &v, &v, |n| {
            assert_eq!(n, 4);
            x
        })
        .unwrap();
        assert_eq!(c.id, v[x as usize]);
    }
}
#[test]
fn invalid_hosts_duplicates_and_out_of_bounds_draws_fail_before_assignment() {
    let v = options();
    assert!(
        pick("minecraft:stick", 1, &v, &v, |_| panic!(
            "wrong host cannot draw"
        ))
        .is_err()
    );
    assert!(
        pick("minecraft:goat_horn", 2, &v, &v, |_| panic!(
            "invalid stack cannot draw"
        ))
        .is_err()
    );
    assert!(pick("minecraft:goat_horn", 1, &v[..1], &v, |_| 1).is_err());
    let duplicate = vec![v[0].clone(), v[0].clone()];
    assert!(
        pick("minecraft:goat_horn", 1, &duplicate, &v, |_| panic!(
            "duplicate cannot draw"
        ))
        .is_err()
    );
    assert!(
        pick("minecraft:goat_horn", 1, &v, &v[1..], |_| panic!(
            "unknown cannot draw"
        ))
        .is_err()
    );
}

//! Position-seeded model selection in Java Edition 26.4.1.
pub fn seed_for_block([x,y,z]:[i32;3])->i64 {
    // Java multiplies x as int before widening to long.
    let mixed = i64::from(x.wrapping_mul(3_129_871)) ^ (i64::from(z)*116_129_781) ^ i64::from(y);
    mixed.wrapping_mul(mixed).wrapping_mul(42_317_861).wrapping_add(mixed.wrapping_mul(11)) >> 16
}

pub fn next_bounded(seed:i64,bound:u32)->u32 {
    assert!((1..=i32::MAX as u32).contains(&bound));
    const MASK:u64=(1<<48)-1;
    const MULTIPLIER:u64=0x5deece66d;
    let mut state=(seed as u64 ^ MULTIPLIER)&MASK;
    loop {
        state=state.wrapping_mul(MULTIPLIER).wrapping_add(11)&MASK;
        let bits=(state>>17) as u32;
        if bound.is_power_of_two() {return ((u64::from(bound)*u64::from(bits))>>31) as u32;}
        let result=bits%bound;
        // The JVM rejects the incomplete last bucket via signed int overflow.
        if bits-result+bound-1 <= i32::MAX as u32 {return result;}
    }
}

#[test]
#[ignore="uses the vanilla Java RandomSource oracle"]
fn java_position_random_oracle() {
    let terrain=std::fs::read_to_string(std::env::var_os("MC_WEIGHTED_POS").unwrap()).unwrap();
    let rand=std::fs::read_to_string(std::env::var_os("MC_WEIGHTED_RNG").unwrap()).unwrap();
    assert_eq!(terrain.lines().count(),4096);
    assert_eq!(rand.lines().count(),1024);
    for row in terrain.lines() {
        let v:Vec<i64>=row.split_whitespace().map(|n|n.parse().unwrap()).collect();
        let seed=seed_for_block([v[1] as i32,v[2] as i32,v[3] as i32]);
        assert_eq!(seed,v[4],"block seed row {row}");
        assert_eq!(next_bounded(seed,4),v[5] as u32,"variant row {row}");
    }
    for row in rand.lines() {
        let v:Vec<i64>=row.split_whitespace().map(|n|n.parse().unwrap()).collect();
        assert_eq!(next_bounded(v[0],v[1] as u32),v[2] as u32,"bounded RNG row {row}");
    }
}

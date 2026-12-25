//! Atomic ore-event RNG snapshot. Xoroshiro128++/bounded donor primitive:
//! BrendanH18/VoxelCraft af4618ba05e64ba59d168053767733027af32488,
//! src/world/loot.rs SHA256 4639544256562d0b1069cf7d6ae95ba253ffe52f8bf274228b5b79159cea8e0b.
//! MIT notice in third_party/voxel-loot/LICENSE-MIT. Atomic uses one explicit
//! independent ore stream; never claims Java named sequence / seed parity.
use serde::{Deserialize, Serialize};
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct OreRng {
    #[serde(with = "hex_word")]
    lo: u64,
    #[serde(with = "hex_word")]
    hi: u64,
}
mod hex_word {
    use serde::{Deserialize, Deserializer, Serializer, de::Error};
    pub(super) fn serialize<S: Serializer>(x: &u64, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("{x:016x}"))
    }
    pub(super) fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u64, D::Error> {
        let s = String::deserialize(d)?;
        if s.len() != 16
            || !s
                .bytes()
                .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
        {
            return Err(D::Error::custom("invalid Atomic RNG word"));
        }
        u64::from_str_radix(&s, 16).map_err(D::Error::custom)
    }
}
fn mix(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}
impl OreRng {
    // One explicit Atomic-only domain-separated sequence. This is *not*
    // RandomSequences::sequence_of, no MD5/named-sequence reconstruction.
    pub(crate) fn fresh(seed: u64) -> Self {
        let lo = seed ^ 0x61746f6d69632d6f;
        Self {
            lo: mix(lo),
            hi: mix(lo.wrapping_add(0x9e3779b97f4a7c15)),
        }
    }
    pub(crate) fn valid(self) -> bool {
        self.lo | self.hi != 0
    }
    pub fn next_long(&mut self) -> u64 {
        let a = self.lo;
        let mut b = self.hi;
        let result = a.wrapping_add(b).rotate_left(17).wrapping_add(a);
        b ^= a;
        self.lo = a.rotate_left(49) ^ b ^ (b << 21);
        self.hi = b.rotate_left(28);
        result
    }
    pub(crate) fn draw(&mut self, n: u32) -> Result<u32, String> {
        if !self.valid() || n == 0 || n > i32::MAX as u32 {
            return Err("invalid Atomic ore RNG".into());
        }
        // Same donor rejection criterion; a pathological endless stream is
        // refused after 128 attempts. A staged failure cannot advance live RNG.
        for _ in 0..128 {
            let product = (self.next_long() as u32 as u64) * n as u64;
            let low = product as u32;
            if low >= n || low >= n.wrapping_neg() % n {
                return Ok((product >> 32) as u32);
            }
        }
        Err("Atomic ore RNG rejection budget".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn exact_independent_donor_bounded_stream_and_roundtrips() {
        let mut lines = include_str!("../../tools/ore-rng264/reference.txt").lines();
        let first = lines.next().unwrap();
        let mut r = OreRng::fresh(42);
        assert_eq!(format!("{:016x} {:016x}", r.lo, r.hi), first);
        for line in lines {
            let parts = line.split_whitespace().collect::<Vec<_>>();
            let bound = parts[0].parse().unwrap();
            let expected: u32 = parts[1].parse().unwrap();
            assert_eq!(r.draw(bound).unwrap(), expected);
            assert_eq!(format!("{:016x}", r.lo), parts[2]);
            assert_eq!(format!("{:016x}", r.hi), parts[3]);
            let bytes = serde_json::to_vec(&r).unwrap();
            let read: OreRng = serde_json::from_slice(&bytes).unwrap();
            assert_eq!(r, read);
            assert_eq!(serde_json::to_vec(&read).unwrap(), bytes);
        }
        let previous = r;
        assert!(r.draw(0).is_err());
        assert_eq!(r, previous);
        assert!(r.draw(u32::MAX).is_err());
        assert_eq!(r, previous);
        let zero = OreRng { lo: 0, hi: 0 };
        assert!(!zero.valid());
        assert!(
            serde_json::from_str::<OreRng>(r#"{"lo":"00000000000000FF","hi":"0000000000000001"}"#)
                .is_err()
        );
        assert!(serde_json::from_str::<OreRng>(r#"{"lo":1,"hi":2}"#).is_err());
    }
}

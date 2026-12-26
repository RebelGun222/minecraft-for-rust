use atomic_voxelgen::{Generator, CHUNK_SIZE};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

const FIXTURE: &str = include_str!("streaming-donor264.tsv");
const PLAN: &str = include_str!("../../../tools/worldgen-probe264/streaming-plan.tsv");

#[test]
fn preregistered_streaming_edges_and_far_tiles_match_independent_native_mit_donor() {
    let planned: BTreeSet<(i64,i32,i32)> = PLAN.lines()
        .filter(|l| !l.starts_with('#') && !l.starts_with("seed"))
        .map(|l| {
            let p: Vec<_> = l.split('\t').collect();
            assert_eq!(p.len(),3);
            (p[0].parse().unwrap(), p[1].parse().unwrap(), p[2].parse().unwrap())
        }).collect();
    assert_eq!(planned.len(),24);
    let mut seen = BTreeSet::new();
    let mut tiles = 0;
    let mut failures = Vec::new();
    for line in FIXTURE.lines().skip(1) {
        let f: Vec<_> = line.split('\t').collect();
        assert_eq!(f.len(),9);
        let (seed,x,z): (i64,i32,i32) = (f[0].parse().unwrap(), f[1].parse().unwrap(), f[2].parse().unwrap());
        assert!(seen.insert((seed,x,z)), "duplicate fixture row {seed} {x} {z}");
        let g = Generator::new(seed);
        let (cx,cz) = (x*32+16,z*32+16);
        let expected_h: i32 = f[3].parse().unwrap();
        let (top,below): (i32,i32) = (f[5].parse().unwrap(),f[7].parse().unwrap());
        assert_eq!(top,(expected_h-1).div_euclid(32));
        assert_eq!(below,top-1);
        let h = g.height(cx,cz);
        let biome = g.biome(cx,cz);
        if (h,biome)!=(expected_h,f[4]) {
            failures.push(format!("{seed} ({x},{z}) center height/biome expected {expected_h}/{} actual {h}/{biome}", f[4]));
        }
        for (y,expected) in [(top,f[6]),(below,f[8])] {
            let tile = g.tile([x,y,z]).expect("preregistered donor tile supported");
            let mut sha = Sha256::new();
            for ly in 0..CHUNK_SIZE {
                for lz in 0..CHUNK_SIZE {
                    for lx in 0..CHUNK_SIZE {
                        let (block,state) = tile.get([lx,ly,lz]).unwrap();
                        sha.update(block.to_le_bytes());
                        sha.update([state]);
                    }
                }
            }
            let actual = format!("{:x}",sha.finalize());
            if actual!=expected { failures.push(format!("{seed} ({x},{y},{z}) digest expected {expected} actual {actual}")); }
            tiles+=1;
        }
    }
    assert_eq!(seen,planned);
    assert_eq!(tiles,48);
    assert!(failures.is_empty(),"{} mismatches:\n{}",failures.len(),failures.join("\n"));
    eprintln!("24 center height/biome pairs and {tiles} full raw tile digests matched independent native donor");
}

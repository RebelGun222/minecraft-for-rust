use atomic_voxelgen::{Generator,CHUNK_SIZE};
use sha2::{Digest,Sha256};
#[test]
fn six_raw_donor_cells_streams_match_pinned_oracle() {
 for (seed,at,expected) in [
 (42, [0,2,0], "790ce450928ea34b150481a641be91ebd9e68ec4d448f95e6dd2afc2f76334be"),
(42, [0,3,0], "c7b75168f4af53d1bcd614ddc1efc4f5a9a8d96fca27627e91f616f01491cb55"),
(42, [-1,3,0], "d2607fc6f71a27876fa80baa056d6d05defe50707d44ab94d67517ad6fe28e33"),
(43, [0,2,0], "9ff6b49187b445dd8712e93711a21c1f47725b1093b581ee090efeda8aee6d6c"),
(43, [0,3,0], "b6d1d0299dca93372f07ada95f8f1d88a89f2168999b89dae2daf1efabde332d"),
(43, [-1,3,0], "a24c417fafa9d61a555599fa48dcebf7b3ed4bb38cc0e74b10c37d6893795ac0")
 ] {
    let g=Generator::new(seed);
    let tile=g.tile(at).expect("admitted chunk coords");
    let mut digest=Sha256::new();
    for y in 0..CHUNK_SIZE { for z in 0..CHUNK_SIZE { for x in 0..CHUNK_SIZE {
        let (id,state)=tile.get([x,y,z]).unwrap();
        digest.update(id.to_le_bytes()); digest.update([state]);
    }}}
    assert_eq!(format!("{:x}",digest.finalize()),expected,"{seed} {at:?}");
 }
}
#[test]
fn invalid_chunk_or_local_cell_is_not_air() {
 let g=Generator::new(-7);
 assert!(g.tile([i32::MAX,3,0]).is_none());
 assert!(g.tile([0,-1,0]).is_none());
 assert!(g.tile([0,8,0]).is_none());
 assert!(g.tile([0,3,-1]).unwrap().get([32,0,0]).is_none());
}

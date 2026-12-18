pub(crate) mod block_column;
pub(crate) mod block_pile;
pub(crate) mod structure_order;
#[allow(dead_code)]
pub mod structure_spread;
pub mod position_random;
pub mod block_models;
pub mod block_target;
pub mod block_collision;
pub mod core;
pub mod vec_delta_codec;
pub mod client_chunk_cache;
pub mod simple_bit_storage;
#[cfg(test)]
#[test]
#[ignore="uses vectors emitted by tests/Parity.java from the checked 26.4.1 jar"]
fn java_parity(){
    use self::{core::{section_pos as s,chunk_pos as c},vec_delta_codec::VecDeltaCodec as V,client_chunk_cache::Storage};
    let rows=std::fs::read_to_string(std::env::var("MC_VECTORS").unwrap()).unwrap();
    assert_eq!(rows.lines().count(),4096);
    for row in rows.lines(){
        let a:Vec<i64>=row.split_whitespace().map(|n|n.parse().unwrap()).collect();
        let [x,y,z,q]=[0,1,2,3].map(|i:usize|a[i] as i32);
        assert_eq!(s::as_long([x,y,z]),a[4]);
        assert_eq!(s::of(a[4]).map(i64::from),a[5..8]);
        assert_eq!(s::relative(q).map(i64::from),a[8..11]);
        assert_eq!(c::pack(x,z),a[11]);assert_eq!(c::unpack(a[11]),(a[12]as i32,a[13]as i32));
        let f=f64::from_bits(a[14] as u64);
        assert_eq!(V::encode(f),a[15]);assert_eq!(V::encoding_precision_loss(f).to_bits(),a[16] as u64);
        assert_eq!(V::is_delta_too_big([a[17],0,0]),a[18]!=0);
        assert_eq!(Storage::calculate_storage_range(q%33),a[19]as i32);
    }
}

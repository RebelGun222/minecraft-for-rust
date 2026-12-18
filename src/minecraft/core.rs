// Ported from 26.4.1 BlockPos, SectionPos and ChunkPos (Java long is signed).
pub mod block_pos {
    pub fn as_long([x,y,z]:[i32;3])->i64{
        ((x as i64&0x3ffffff)<<38)|((z as i64&0x3ffffff)<<12)|(y as i64&4095)
    }
    pub fn of(p:i64)->[i32;3]{[(p>>38) as i32,(p<<52>>52) as i32,(p<<26>>38) as i32]}
}
pub mod section_pos {
    pub fn block_to_section_coord(x:i32)->i32{x>>4}
    pub fn section_relative(x:i32)->usize{(x&15) as usize}
    pub fn of(s:i64)->[i32;3]{[(s>>42) as i32,(s<<44>>44) as i32,(s<<22>>42) as i32]}
    pub fn relative(q:i32)->[i32;3]{[(q>>8)&15,q&15,(q>>4)&15]}
    #[cfg(test)]
    pub fn as_long([x,y,z]:[i32;3])->i64{
        ((x as i64&0x3fffff)<<42)|((z as i64&0x3fffff)<<20)|(y as i64&0xfffff)
    }
}
pub mod chunk_pos {
    pub fn unpack(v:i64)->(i32,i32){(v as i32,(v>>32)as i32)}
    #[cfg(test)]
    pub fn pack(x:i32,z:i32)->i64{(x as u32 as i64)|((z as i64)<<32)}
}

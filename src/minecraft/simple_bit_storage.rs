// SimpleBitStorage.unpack: each word starts at bit zero, high padding is unused.
pub fn unpack(data:&[u64],bits:usize,size:usize)->Vec<u32>{
    let per=64/bits;
    let mask=(1u64<<bits)-1;
    let mut out=vec![0;size];
    for (dest,&word) in out.chunks_mut(per).zip(data){
        let mut current=word;
        for value in dest{*value=(current&mask)as u32;current>>=bits;}
    }
    out
}

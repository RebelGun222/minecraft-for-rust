// ClientChunkCache and its nested Storage. All mutations run on the window thread.
use crate::chunk::Column;
use super::core::section_pos::{block_to_section_coord as section,section_relative as rel};

pub struct Storage {
    pub center:(i32,i32),
    radius:i32,
    range:i32,
    chunks:Vec<Option<Column>>,
}
impl Storage{
    pub fn calculate_storage_range(distance:i32)->i32{distance.max(2)+3}
    pub fn new(distance:i32)->Self{
        let radius=Self::calculate_storage_range(distance);
        let range=2*radius+1;
        Self{radius,range,center:(0,0),chunks:(0..range*range).map(|_|None).collect()}
    }
    pub fn get_index(&self,x:i32,z:i32)->usize{
        (z.rem_euclid(self.range)*self.range+x.rem_euclid(self.range)) as usize
    }
    pub fn in_range(&self,x:i32,z:i32)->bool{
        x.abs_diff(self.center.0)<=self.radius as u32 && z.abs_diff(self.center.1)<=self.radius as u32
    }
    pub fn get_chunk(&self,x:i32,z:i32)->Option<&Column>{
        if !self.in_range(x,z){return None}
        self.chunks[self.get_index(x,z)].as_ref().filter(|c|c.x==x && c.z==z)
    }
    pub fn replace_with_packet_data(&mut self,c:Column){
        if self.in_range(c.x,c.z){let i=self.get_index(c.x,c.z);self.chunks[i]=Some(c)}
    }
    pub fn drop_chunk(&mut self,x:i32,z:i32){
        if self.get_chunk(x,z).is_some(){let i=self.get_index(x,z);self.chunks[i]=None;}
    }
    pub fn update_view_radius(&mut self,d:i32){
        if self.radius==Self::calculate_storage_range(d){return}
        let mut other=Self::new(d);
        other.center=self.center;
        for chunk in self.chunks.iter_mut().filter_map(Option::take){other.replace_with_packet_data(chunk)}
        *self=other;
    }
    pub fn set_server_verified_block_state(&mut self,[x,y,z]:[i32;3],state:u32){
        let (cx,cz)=(section(x),section(z));
        if self.get_chunk(cx,cz).is_none(){return}
        let i=self.get_index(cx,cz);
        let c=self.chunks[i].as_mut().unwrap();
        let sy=section(y)+4;
        if let Some(s)=c.sections.get_mut(sy as usize){
            let pos=(rel(y)<<8)|(rel(z)<<4)|rel(x);
            let old=std::mem::replace(&mut s.blocks[pos],state);
            if old==0 && state!=0{s.non_air=s.non_air.saturating_add(1)}
            if old!=0 && state==0{s.non_air=s.non_air.saturating_sub(1)}
        }
    }
}
#[test]
fn ring_wrap(){
    let mut s=Storage::new(2);
    let col=|x|Column{x,z:0,sections:vec![]};
    s.replace_with_packet_data(col(-5));s.center=(1,0);
    s.replace_with_packet_data(col(6));s.drop_chunk(-5,0);
    assert_eq!(s.get_chunk(6,0).unwrap().x,6);
    s.update_view_radius(4);assert!(s.get_chunk(6,0).is_some());
}

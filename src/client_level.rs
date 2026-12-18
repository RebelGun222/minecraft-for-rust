use super::*;
use crate::{minecraft::client_chunk_cache::Storage,session::live::{self,Event,Input,Link}};
use std::collections::{HashMap,HashSet};

pub(super) struct Level{
    link:Link,
    cache:Storage,
    origin:IVec3,
    players:HashMap<u32,[f64;3]>,
    dirty:HashSet<(i32,i32)>,
    tiles:HashMap<(i32,i32),Vec<Mesh>>,
    epoch:u32,
    last:f64,
    pub status:String,
    pub closed:bool,
    pub chat:Option<String>,
    dig:Option<([i32;3],u8,f64)>,
    pub messages:Vec<String>,
}
impl Level{
    pub fn new(link:Link)->Self{
        Self{link,cache:Storage::new(4),origin:ivec3(-64,-64,-64),players:HashMap::new(),dirty:HashSet::new(),tiles:HashMap::new(),epoch:0,last:0.,status:"Connecting".into(),closed:false,chat:None,dig:None,messages:vec![]}
    }
    fn relative(&self,p:[f64;3])->Vec3{
        vec3((p[0]-self.origin.x as f64)as f32,(p[1]+64.)as f32,(p[2]-self.origin.z as f64)as f32)
    }
    fn mark(&mut self,x:i32,z:i32){
        for (dx,dz) in [(0,0),(1,0),(-1,0),(0,1),(0,-1)]{self.dirty.insert((x+dx,z+dz));}
    }
    fn reset_region(&mut self,w:&mut World){
        self.tiles.clear();self.dirty.clear();*w=World::new();
        for x in 0..8{for z in 0..8{self.dirty.insert(((self.origin.x>>4)+x,(self.origin.z>>4)+z));}}
    }
    pub fn poll(&mut self,w:&mut World,t:&Texture2D,eye:&mut Vec3,yaw:&mut f32,pitch:&mut f32,slot:&mut usize,speed:&mut f32){
        if self.closed && is_key_pressed(KeyCode::R){
            *self=Self::new(live::start(self.link.host.clone(),self.link.port,self.link.name.clone()));*w=World::new();
        }
        for _ in 0..96{
            let Ok(event)=self.link.events.try_recv() else{break};
            match event{
                Event::Closed(s)=>{self.closed=true;self.status=format!("{} / R reconnect",s);self.chat=None;}
                Event::Text(s)=>{self.messages.push(s);if self.messages.len()>4{self.messages.remove(0);}}
                Event::Slot(i)=>*slot=i,
                Event::Center(x,z)=>{self.cache.center=(x,z);}
                Event::Radius(d)=>{self.cache.update_view_radius(d);self.reset_region(w);}
                Event::Spawn(p,a,e)=>{
                    let x=(p[0].floor()as i32)>>4;let z=(p[2].floor()as i32)>>4;
                    if self.epoch==0{self.cache.center=(x,z)}
                    self.epoch=e;self.origin=ivec3(x*16-64,-64,z*16-64);
                    self.reset_region(w);
                    *eye=self.relative(p)+Vec3::Y*1.62;
                    *yaw=(a[0]+90.).to_radians();*pitch=(-a[1]).to_radians().clamp(-1.54,1.54);
                    *speed=0.;self.dig=None;self.status="Live".into();
                }
                Event::Chunk(c)=>{self.mark(c.x,c.z);self.cache.replace_with_packet_data(c);}
                Event::Unload(x,z)=>{self.cache.drop_chunk(x,z);self.mark(x,z);}
                Event::Block(p,id)=>{self.cache.set_server_verified_block_state(p,id);self.mark(p[0]>>4,p[2]>>4);}
                Event::Player(id,p)=>{self.players.insert(id,p);}
                Event::Remove(id)=>{self.players.remove(&id);}
            }
        }
        if self.epoch==0{return}
        let shift=ivec3((eye.x.floor()as i32>>4)-4,0,(eye.z.floor()as i32>>4)-4);
        if shift.x.abs()>=2 || shift.z.abs()>=2{
            self.origin+=shift*16;*eye-=(shift*16).as_vec3();self.reset_region(w);
        }
        let mut rebuild=vec![];
        for (cx,cz) in self.dirty.drain(){
            let (x,z)=(cx as i64*16-self.origin.x as i64,cz as i64*16-self.origin.z as i64);
            if !(0..128).contains(&x)||!(0..128).contains(&z){continue}
            let (x,z)=(x as i32,z as i32);
            for y in 0..w.height{for dz in 0..16{
                let i=index(ivec3(x,y,z+dz)).unwrap();w.cells[i..i+16].fill(0);
            }}
            self.tiles.remove(&(cx,cz));
            if let Some(c)=self.cache.get_chunk(cx,cz){
                w.load_at(c,x,z);rebuild.push((cx,cz,x,z));
            }
        }
        for (cx,cz,x,z) in rebuild{self.tiles.insert((cx,cz),w.region(t,x,z,16));}
        if self.closed{return}
        if let Some(line)=&mut self.chat{
            while let Some(c)=get_char_pressed(){if !c.is_control()&&line.len()<250{line.push(c)}}
            if is_key_pressed(KeyCode::Backspace){line.pop();}
            if is_key_pressed(KeyCode::Enter){
                let msg=self.chat.take().unwrap();if !msg.is_empty(){let _=self.link.commands.try_send(Input::Chat(msg));}
            }else if is_key_pressed(KeyCode::Escape){self.chat=None;}
        }else if is_key_pressed(KeyCode::T){while get_char_pressed().is_some(){} self.chat=Some(String::new())}
    }
    pub fn ready(&self,eye:Vec3)->bool{
        let p=eye.floor().as_ivec3()+self.origin;
        self.epoch>0 && !self.closed && self.tiles.contains_key(&(p.x>>4,p.z>>4))
    }
    pub fn tick(&mut self,w:&World,eye:Vec3,yaw:f32,pitch:f32,slot:usize,old:usize,target:Option<(IVec3,IVec3)>,hit:Vec3,active:bool){
        if !self.ready(eye){return}
        let now=get_time();
        let send=|i|{let _=self.link.commands.try_send(i);};
        if now-self.last>=0.05{
            let p=[self.origin.x as f64+eye.x as f64,eye.y as f64-65.62,self.origin.z as f64+eye.z as f64];
            send(Input::Move(p,[yaw.to_degrees()-90.,-pitch.to_degrees()],w.hits(eye-Vec3::Y*0.04),self.epoch));
            self.last=now;
        }
        if old!=slot{send(Input::Slot(slot))}
        let selected=target.filter(|_|active).map(|(p,near)|{
            let n=near-p;
            let face=match (n.x,n.y,n.z){(_, -1,_)=>0,(_,1,_)=>1,(_,_, -1)=>2,(_,_,1)=>3,(-1,_,_)=>4,_=>5};
            ((p+self.origin).to_array(),face,(hit-p.as_vec3()).to_array())
        });
        if let Some((p,f,start))=self.dig{
            if !is_mouse_button_down(MouseButton::Left)||selected.map(|s|s.0)!=Some(p){
                send(Input::Click(p,f,2,[0.;3]));self.dig=None;
            }else if now-start>=1.5{send(Input::Click(p,f,3,[0.;3]));self.dig=None;}
        }
        if let Some((p,f,h))=selected{
            if is_mouse_button_pressed(MouseButton::Left){send(Input::Click(p,f,0,h));self.dig=Some((p,f,now));}
            if is_mouse_button_pressed(MouseButton::Right){send(Input::Click(p,f,4,h));}
        }
    }
    pub fn render(&self){
        for ms in self.tiles.values(){for m in ms{draw_mesh(m)}}
        for &p in self.players.values(){
            let pos=self.relative(p);
            for (offset,size,col) in [
                (vec3(0.,1.55,0.),vec3(0.5,0.5,0.5),Color::from_rgba(189,137,94,255)),
                (vec3(0.,0.97,0.),vec3(0.5,0.67,0.3),DARKGREEN),
                (vec3(-0.14,0.32,0.),vec3(0.24,0.64,0.26),DARKBLUE),
                (vec3(0.14,0.32,0.),vec3(0.24,0.64,0.26),DARKBLUE),
                (vec3(-0.36,0.97,0.),vec3(0.2,0.67,0.26),BROWN),
                (vec3(0.36,0.97,0.),vec3(0.2,0.67,0.26),BROWN)]{draw_cube(pos+offset,size,None,col)}
        }
    }
    pub fn hud(&self,slot:usize){
        draw_text(&format!("{} | {} chunks | {} players | slot {}",self.status,self.tiles.len(),self.players.len(),slot+1),18.,80.,21.,WHITE);
        for (i,s) in self.messages.iter().rev().enumerate(){draw_text(s,16.,screen_height()-52.-i as f32*24.,20.,WHITE);}
        if let Some(s)=&self.chat{draw_rectangle(0.,screen_height()-40.,screen_width(),40.,BLACK);draw_text(&format!("> {s}_"),16.,screen_height()-12.,24.,WHITE);}
    }
}

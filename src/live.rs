use super::*;
use std::sync::mpsc::{self,Receiver,SyncSender};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::time::SystemTime;

pub enum Event {
    Center(i32,i32), Radius(i32), Chunk(chunk::Column), Unload(i32,i32), Block([i32;3],u32),
    Spawn([f64;3],[f32;2],u32), Player(u32,[f64;3]), Remove(u32),
    Text(String), Closed(String), Slot(usize),
}
pub enum Input {
    Move([f64;3],[f32;2],bool,u32), Click([i32;3],u8,u8,[f32;3]), Slot(usize), Chat(String)
}
pub struct Link{
    pub events:Receiver<Event>,
    pub commands:SyncSender<Input>,
    pub host:String,pub port:u16,pub name:String,
}
pub fn start(host:String,port:u16,name:String)->Link{
    let (tx,events)=mpsc::sync_channel(64);
    let (commands,rx)=mpsc::sync_channel(32);
    let link=Link{events,commands,host:host.clone(),port,name:name.clone()};
    std::thread::spawn(move||{
        let result=Player::local(&name).and_then(|p|open(&host,port,p)).and_then(|mut w|exchange(&mut w,&tx,rx));
        let _=tx.send(Event::Closed(match result{Ok(())=>"Disconnected".into(),Err(e)=>format!("{e:#}")}));
    });
    link
}
use crate::minecraft::{core::{block_pos::{of as block,as_long as packed},section_pos,chunk_pos},vec_delta_codec::VecDeltaCodec};
fn coords(d:&mut &[u8])->Result<[f64;3]>{
    let mut p=[0.;3];for v in &mut p{*v=f64::from_be_bytes(array(d)?);ensure!(v.is_finite()&&v.abs()<32000000.,"invalid position");}Ok(p)
}
fn delta(d:&mut &[u8],pos:&mut [f64;3])->Result<()>{
    let steps=read_varint(d)?>>1;
    ensure!(steps<=1024,"too many movement steps");
    if steps>0{byte(d)?;}
    for _ in 0..steps.max(1){
        if steps>0{read_varint(d)?;}
        let mut dxyz=[0;3];for n in &mut dxyz{*n=i16::from_be_bytes(array(d)?) as i64;}
        *pos=VecDeltaCodec{base:*pos}.decode_xyz(dxyz);
    }
    Ok(())
}
fn section(mut d:&[u8],mut emit:impl FnMut(Event)->Result<()>)->Result<()>{
    let s=i64::from_be_bytes(array(&mut d)?);
    let [x,y,z]=section_pos::of(s);
    for _ in 0..count(&mut d,4096)?{
        let mut v=0u64;
        for shift in (0..=42).step_by(7){
            let b=byte(&mut d)?;v|=((b&127) as u64)<<shift;
            if b<128{break}ensure!(shift<42,"bad section update");
        }
        let [dx,dy,dz]=section_pos::relative(v as i32);
        emit(Event::Block([x*16+dx,y*16+dy,z*16+dz],(v>>12)as u32))?;
    }
    Ok(())
}
fn click(w:&mut Socket,p:[i32;3],face:u8,action:u8,hit:[f32;3],seq:u32)->Result<()>{
    let mut data=vec![if action==4{0}else{action}];
    data.extend(packed(p).to_be_bytes());data.push(face);
    if action==4{
        for v in hit{data.extend(v.clamp(0.,1.).to_be_bytes())}
        data.extend([0,0]);
    }
    write_varint(seq,&mut data);
    w.send(if action==4{66}else{41},&data)
}
fn exchange(w:&mut Socket,tx:&SyncSender<Event>,rx:Receiver<Input>)->Result<()>{
    let emit=|e|tx.send(e).map_err(|_|anyhow::anyhow!("window closed"));
    let mut pose=Pose::default();
    let mut actors=HashMap::<u32,[f64;3]>::new();
    let mut epoch=0u32;
    let mut seq=0u32;
    let mut loaded=false;
    let mut terrain=false;
    let mut last_packet=Instant::now();
    loop{
        for _ in 0..32{
            let command=match rx.try_recv(){
                Ok(cmd)=>cmd,Err(mpsc::TryRecvError::Disconnected)=>return Ok(()),Err(_)=>break
            };
            match command{
                Input::Move(p,a,g,e) if e==epoch && loaded=>{
                    pose.xyz=p;pose.angles=a;
                    let mut data=vec![];for v in p{data.extend(v.to_be_bytes())}
                    for v in a{data.extend(v.to_be_bytes())}data.push(g as u8);
                    w.send(31,&data)?;w.send(13,&[])?;
                }
                Input::Slot(i)=>w.send(54,&(i as u16).to_be_bytes())?,
                Input::Click(p,f,action,h)=>{seq=seq.wrapping_add(1);click(w,p,f,action,h,seq)?}
                Input::Chat(s)=>{
                    let mut b=vec![];write_string(&s,&mut b)?;
                    b.extend((SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_millis()as i64).to_be_bytes());
                    b.extend([0;8]);b.extend([0,0,0,0,0,1]);w.send(9,&b)?;
                }
                _=>()
            }
        }
        w.stream.set_nonblocking(true)?;
        let ready=w.stream.peek(&mut [0u8]);
        w.stream.set_nonblocking(false)?;
        match ready{
            Ok(0)=>bail!("Server closed the connection"),
            Err(e) if e.kind()==ErrorKind::WouldBlock=>{
                ensure!(last_packet.elapsed()<Duration::from_secs(60),"Server timed out");
                std::thread::sleep(Duration::from_millis(4));continue;
            }
            Err(e)=>return Err(e.into()),_=>()
        }
        let packet=w.recv()?;last_packet=Instant::now();
        let mut d=packet.as_slice();let id=read_varint(&mut d)?;
        match id{
            1=>{
                let entity=read_varint(&mut d)?;take(&mut d,16)?;
                if read_varint(&mut d)?==161 && actors.len()<512{
                    let p=coords(&mut d)?;actors.insert(entity,p);emit(Event::Player(entity,p))?;
                }
            }
            9=>{let p=block(i64::from_be_bytes(array(&mut d)?));emit(Event::Block(p,read_varint(&mut d)?))?;}
            12=>w.send(11,&4f32.to_be_bytes())?,
            22=>no_cookie(w,21,d)?,
            33=>bail!("Disconnected by server"),
            36|55|56|129=>{
                let entity=read_varint(&mut d)?;
                if let Some(p)=actors.get_mut(&entity){
                    if id==36{if read_varint(&mut d)?!=0{continue}*p=coords(&mut d)?;}
                    else if id==129{let mut dest=coords(&mut d)?;take(&mut d,32)?;let flags=u32::from_be_bytes(array(&mut d)?);for i in 0..3{if flags&(1<<i)!=0{dest[i]+=p[i]}}*p=dest;}
                    else{delta(&mut d,p)?}
                    emit(Event::Player(entity,*p))?;
                }
            }
            39=>{let (x,z)=chunk_pos::unpack(i64::from_be_bytes(array(&mut d)?));emit(Event::Unload(x,z))?;}
            46 if d.len()==8=>w.send(28,d)?,
            47=>{emit(Event::Chunk(chunk::decode(d)?))?;terrain=true;}
            51=>{println!("Live entity {}",i32::from_be_bytes(array(&mut d)?));}
            63 if d.len()==4=>w.send(45,d)?,
            67=>{
                read_varint(&mut d)?; take(&mut d,16)?;read_varint(&mut d)?;
                if byte(&mut d)?!=0{take(&mut d,256)?;}
                let msg=read_string(&mut d)?;
                emit(Event::Text(msg.chars().filter(|c|!c.is_control()).take(256).collect()))?;
            }
            74=>{
                pose.teleport(w,d)?;
                ensure!(pose.xyz.iter().all(|v|v.abs()<32000000.),"invalid spawn");
                epoch=epoch.wrapping_add(1);emit(Event::Spawn(pose.xyz,pose.angles,epoch))?;
            }
            79=>for _ in 0..count(&mut d,65536)?{let e=read_varint(&mut d)?;if actors.remove(&e).is_some(){emit(Event::Remove(e))?;}},
            83=>decline_pack(w,50,d)?,
            85|121=>bail!("Dimension or configuration changed. Reconnect with R"),
            87=>section(d,emit)?,
            97=>emit(Event::Center(read_varint(&mut d)? as i32,read_varint(&mut d)? as i32))?,
            98=>emit(Event::Radius(count(&mut d,64)?.min(4) as i32))?,
            108=>emit(Event::Slot(count(&mut d,8)?))?,
            _=>()
        }
        if !loaded && terrain && epoch!=0{w.send(44,&[])?;loaded=true;}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn negative_positions(){for p in [[-1,-64,23],[30_000_000,319,-30_000_000]]{assert_eq!(block(packed(p)),p)}}
    #[test]fn relative_movement(){
        let mut p=[1.,2.,3.];delta(&mut &[1,16,0,240,0,0,0][..],&mut p).unwrap();
        assert_eq!(p,[2.,1.,3.]);
        delta(&mut &[4,0,1,16,0,0,0,0,0,1,16,0,0,0,0,0][..],&mut p).unwrap();
        assert_eq!(p,[4.,1.,3.]);
    }
    #[test]fn section_update(){
        let mut bytes=(-1i64).to_be_bytes().to_vec();bytes.push(1);write_varint(0x1abc,&mut bytes);
        section(&bytes,|e|{assert!(matches!(e,Event::Block([-6,-4,-5],1)));Ok(())}).unwrap();
    }
}

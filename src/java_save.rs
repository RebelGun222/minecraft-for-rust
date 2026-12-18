//! Read-only Java 26.4.1 Overworld snapshot. Never locks, upgrades, or writes Java saves.
use std::{collections::HashMap, fs::File, io::{Read, Seek, SeekFrom}, path::{Path, PathBuf}, sync::OnceLock};
use anyhow::{Context, Result, bail, ensure};
use flate2::read::{GzDecoder,ZlibDecoder};
use crate::{chunk::{Column,Section}, wire::{array,byte,take}};

const VERSION:i32=5141;
const LIMIT:usize=8*1024*1024;
type Fields=HashMap<String,Tag>;
enum Tag { Ignore, Int(i32), Long(i64), Float(f32), Str(String), List(Vec<Tag>), Compound(Fields), Ints(Vec<i32>), Longs(Vec<u64>) }

fn string(input:&mut &[u8])->Result<String>{
    let n=u16::from_be_bytes(array(input)?) as usize;
    let bytes=take(input,n)?;
    if let Ok(s)=std::str::from_utf8(bytes) { return Ok(s.to_owned()); }
    // DataInput.readUTF encodes supplementary characters as UTF-16 surrogate pairs.
    let mut units=Vec::new();
    let mut remaining=bytes;
    while !remaining.is_empty(){
        let a=byte(&mut remaining)?;
        let mut tail=||->Result<u16>{
            let v=byte(&mut remaining)?;
            ensure!(v&0xc0==0x80,"Invalid modified UTF-8");
            Ok(u16::from(v&63))
        };
        let unit=match a {
            0..=127=>u16::from(a),
            0xc0..=0xdf=>(u16::from(a&31)<<6)|tail()?,
            0xe0..=0xef=>(u16::from(a&15)<<12)|(tail()?<<6)|tail()?,
            _=>bail!("Invalid modified UTF-8"),
        };
        units.push(unit);
    }
    Ok(String::from_utf16_lossy(&units))
}
fn len(input:&mut &[u8],width:usize)->Result<usize>{
    let n=u32::from_be_bytes(array(input)?) as usize;
    ensure!(n<=input.len()/width,"NBT length outside payload");
    Ok(n)
}
fn parse(input:&mut &[u8],id:u8,depth:usize,budget:&mut usize)->Result<Tag>{
    ensure!(depth<64 && *budget>0,"NBT complexity limit");
    *budget-=1;
    Ok(match id {
        1=>Tag::Int(i32::from(byte(input)? as i8)),
        2=>Tag::Int(i32::from(i16::from_be_bytes(array(input)?))),
        3=>Tag::Int(i32::from_be_bytes(array(input)?)),
        5=>Tag::Float(f32::from_be_bytes(array(input)?)),
        4=>Tag::Long(i64::from_be_bytes(array(input)?)),
        6=>{take(input,8)?;Tag::Ignore}
        7=>{let n=len(input,1)?;take(input,n)?;Tag::Ignore}
        8=>Tag::Str(string(input)?),
        9=>{
            let ty=byte(input)?;
            let n=len(input,1)?;
            ensure!(n<=*budget && (ty!=0 || n==0),"Invalid NBT list");
            Tag::List((0..n).map(|_|parse(input,ty,depth+1,budget)).collect::<Result<_>>()?)
        }
        10=>{
            let mut fields=Fields::new();
            loop{
                let ty=byte(input)?;
                if ty==0 {break}
                let key=string(input)?;
                let value=parse(input,ty,depth+1,budget)?;
                ensure!(fields.insert(key,value).is_none(),"Duplicate NBT field");
            }
            Tag::Compound(fields)
        }
        11=>{
            let n=len(input,4)?;
            Tag::Ints(take(input,n*4)?.chunks_exact(4).map(|a|i32::from_be_bytes(a.try_into().unwrap())).collect())
        }
        12=>{
            let n=len(input,8)?;
            Tag::Longs(take(input,n*8)?.chunks_exact(8).map(|a|u64::from_be_bytes(a.try_into().unwrap())).collect())
        }
        _=>bail!("Unsupported NBT tag {id}"),
    })
}
fn root(mut input:&[u8])->Result<Fields>{
    ensure!(byte(&mut input)?==10,"Expected named NBT compound");
    string(&mut input)?;
    let Tag::Compound(fields)=parse(&mut input,10,0,&mut 262_144)? else{unreachable!()};
    ensure!(input.is_empty(),"Trailing NBT data");
    Ok(fields)
}
fn bounded(input:impl Read)->Result<Vec<u8>>{
    let mut data=Vec::new();
    input.take((LIMIT+1) as u64).read_to_end(&mut data)?;
    ensure!(data.len()<=LIMIT,"Decompressed save payload too large");
    Ok(data)
}
fn compound<'a>(f:&'a Fields,k:&str)->Result<&'a Fields>{
    match f.get(k){Some(Tag::Compound(f))=>Ok(f),_=>bail!("Missing NBT compound {k}")}
}
fn int(f:&Fields,k:&str)->Result<i32>{
    match f.get(k){Some(Tag::Int(n))=>Ok(*n),_=>bail!("Missing integer {k}")}
}
fn str_tag<'a>(f:&'a Fields,k:&str)->Result<&'a str>{
    match f.get(k){Some(Tag::Str(s))=>Ok(s),_=>bail!("Missing string {k}")}
}
fn version(f:&Fields)->Result<()> {
    let v=int(f,"DataVersion")?;
    ensure!(v==VERSION,"Java data version {v} is not supported (need 26.4.1 / {VERSION})");
    Ok(())
}
type Property=(&'static str,u32,Vec<&'static str>);
type Registry=HashMap<&'static str,(u32,u32,Vec<Property>)>;

fn registry()->&'static Registry {
    static DATA:OnceLock<Registry>=OnceLock::new();
    DATA.get_or_init(||include_str!("../tests/fixtures/26.4.1-save-states.txt").lines().map(|line|{
        let mut p=line.split_whitespace();
        let name=p.next().unwrap();
        let first=p.next().unwrap().parse().unwrap();
        let default=p.next().unwrap().parse().unwrap();
        let properties=p.map(|s|{
            let mut f=s.split(':');
            (f.next().unwrap(),f.next().unwrap().parse().unwrap(),f.next().unwrap().split(',').collect())
        }).collect();
        (name,(first,default,properties))
    }).collect())
}
fn state(name:&str,props:Option<&Fields>)->Result<u32>{
    let &(first,default,ref layout)=registry().get(name).with_context(||format!("Unknown block {name}"))?;
    let Some(props)=props else{return Ok(default)};
    ensure!(props.len()==layout.len(),"Incomplete block properties for {name}");
    let mut id=first;
    for &(key,stride,ref vals) in layout {
        let v=str_tag(props,key)?;
        id+=stride*vals.iter().position(|&s|s==v).with_context(||format!("Invalid {name}/{key}={v}"))? as u32;
    }
    Ok(id)
}
pub(crate) fn default_vanilla_block_id(name:&str)->Result<u32>{state(name,None)}

fn palette_entry(tag:&Tag)->Result<u32>{
    match tag {
        Tag::Str(s)=>state(s,None),
        Tag::Compound(f) if f.len()==1 && f.contains_key("")=>state(str_tag(f,"")?,None),
        Tag::Compound(f)=>state(str_tag(f,"id")?,Some(compound(f,"properties")?)),
        _=>bail!("Invalid block-state palette entry"),
    }
}
fn blocks(fields:&Fields)->Result<Vec<u32>>{
    let Tag::List(entries)=fields.get("palette").context("Missing disk palette")? else{bail!("Invalid disk palette")};
    ensure!((1..=4096).contains(&entries.len()),"Palette size");
    let ids=entries.iter().map(palette_entry).collect::<Result<Vec<_>>>()?;
    if ids.len()==1 {
        ensure!(!fields.contains_key("data"),"Unexpected data in single-entry disk palette");
        return Ok(vec![ids[0];4096]);
    }
    let Tag::Longs(words)=fields.get("data").context("Missing packed blocks")? else{bail!("Invalid packed blocks")};
    let bits=(usize::BITS-(ids.len()-1).leading_zeros()) as usize;
    // Vanilla writes only as many bits as the palette needs to disk, minimum 4.
    let bits=bits.max(4);
    ensure!(words.len()==4096_usize.div_ceil(64/bits),"Incorrect packed block length");
    crate::minecraft::simple_bit_storage::unpack(words,bits,4096).into_iter()
        .map(|n|ids.get(n as usize).copied().context("Palette index outside block palette")).collect()
}
fn biome_cells(fields:&Fields,names:&mut HashMap<String,u32>,size:usize)->Result<Vec<u32>>{
    let Some(Tag::List(entries))=fields.get("palette") else{bail!("Missing biome palette")};
    ensure!((1..=size).contains(&entries.len()),"Biome palette size");
    let mut ids=Vec::new();
    for b in entries{
        let Tag::Str(name)=b else{bail!("Invalid biome identifier")};
        let next=names.len() as u32+1;
        ids.push(*names.entry(name.clone()).or_insert(next));
    }
    if ids.len()==1 {
        ensure!(!fields.contains_key("data"),"Unexpected data in single-entry biome palette");
        return Ok(vec![ids[0];size]);
    }
    let Some(Tag::Longs(words))=fields.get("data") else{bail!("Missing packed biomes")};
    let bits=(usize::BITS-(ids.len()-1).leading_zeros()) as usize;
    ensure!(words.len()==size.div_ceil(64/bits),"Incorrect packed biome length");
    crate::minecraft::simple_bit_storage::unpack(words,bits,size).into_iter()
        .map(|n|ids.get(n as usize).copied().context("Biome index outside palette")).collect()
}
fn read_column<R:Read+Seek>(f:&mut R,x:i32,z:i32,names:&mut HashMap<String,u32>)->Result<Option<Column>>{
    let entry=(x.rem_euclid(32)+z.rem_euclid(32)*32) as u64*4;
    f.seek(SeekFrom::Start(entry))?;
    let mut raw=[0;4]; f.read_exact(&mut raw)?;
    let location=u32::from_be_bytes(raw);
    if location==0 {return Ok(None)}
    let start=u64::from(location>>8)*4096;
    let capacity=(location&255)*4096;
    ensure!(start>=8192 && capacity>=4096,"Invalid Anvil sector location");
    ensure!(start+u64::from(capacity)<=f.seek(SeekFrom::End(0))?,"Anvil sectors past end of file");
    f.seek(SeekFrom::Start(start))?;
    f.read_exact(&mut raw)?;
    let n=u32::from_be_bytes(raw);
    ensure!((1..=capacity-4).contains(&n),"Invalid Anvil chunk size");
    let mut codec=[0];f.read_exact(&mut codec)?;
    let input=f.take(u64::from(n-1));
    let bytes=match codec[0] {
        1=>bounded(GzDecoder::new(input))?,
        2=>bounded(ZlibDecoder::new(input))?,
        3=>bounded(input)?,
        _=>bail!("Unsupported Anvil chunk compression {}",codec[0]),
    };
    let fields=root(&bytes)?;
    version(&fields)?;
    ensure!(int(&fields,"xPos")?==x&&int(&fields,"zPos")?==z,"Anvil chunk coordinate mismatch");
    if str_tag(&fields,"Status")?!="minecraft:full" {return Ok(None)}
    let Tag::List(rows)=fields.get("sections").context("Missing sections")? else{bail!("Invalid sections")};
    ensure!(rows.len()<=26,"Too many Overworld sections");
    let mut sections=(0..24).map(|_| Section{blocks:Vec::new(),biomes:Vec::new(),non_air:0,fluids:0}).collect::<Vec<_>>();
    let mut seen=[false;24];
    for row in rows {
        let Tag::Compound(row)=row else{bail!("Invalid section")};
        let y=int(row,"Y")?;
        if !(-4..20).contains(&y){
            ensure!(matches!(y,-5|20) && !row.contains_key("block_states"),"Chunk outside normal Overworld height");
            continue;
        }
        let i=(y+4) as usize;
        ensure!(!std::mem::replace(&mut seen[i],true),"Duplicate section");
        if row.contains_key("block_states"){
            let cells=blocks(compound(row,"block_states")?)?;
            let n=cells.iter().filter(|&&id|id!=0).count() as u16;
            sections[i].blocks=cells;
            sections[i].non_air=n;
        }
        if row.contains_key("biomes"){
            sections[i].biomes=biome_cells(compound(row,"biomes")?,names,4096)?;
        } else if row.contains_key("noise_biomes"){
            sections[i].biomes=biome_cells(compound(row,"noise_biomes")?,names,64)?;
        }
    }
    Ok(Some(Column{x,z,sections}))
}

pub struct Snapshot {
    pub name:String,
    pub spawn:[i32;3],
    pub angle:[f32;2],
    pub origin:[i32;2],
    pub zoom_seed:Option<i64>,
    pub biome_names:Vec<String>,
    pub columns:Vec<Column>,
}
fn metadata(dir:&Path)->Result<(String,[i32;3],[f32;2],Option<i64>)>{
    let raw=bounded(GzDecoder::new(File::open(dir.join("level.dat"))?))?;
    let fields=root(&raw)?;
    let data=compound(&fields,"Data")?;
    version(data)?;
    let name=str_tag(data,"LevelName")?.to_owned();
    let s=compound(data,"spawn")?;
    ensure!(str_tag(s,"dimension")?=="minecraft:overworld","Only Overworld spawn is supported");
    let Some(Tag::Ints(pos))=s.get("pos") else{bail!("Missing spawn position")};
    let p:[i32;3]=pos.as_slice().try_into().context("Invalid spawn position")?;
    ensure!((-30_000_000..=30_000_000).contains(&p[0])&&(-30_000_000..=30_000_000).contains(&p[2])
        &&(-64..320).contains(&p[1]),"Spawn outside world bounds");
    let angle=["yaw","pitch"].map(|k|match s.get(k){Some(Tag::Float(v)) if v.is_finite()=>*v,_=>0.});
    let seed=compound(data,"WorldGenSettings").ok().and_then(|f|match f.get("seed"){Some(Tag::Long(seed))=>Some(*seed),_=>None});
    Ok((name,p,angle,seed))
}
pub fn open(dir:&Path)->Result<Snapshot>{
    let (name,spawn,angle,seed)=metadata(dir)?;
    let mut names=HashMap::new();
    let region=dir.join("dimensions/minecraft/overworld/region");
    let mut files=HashMap::<(i32,i32),Option<File>>::new();
    let (cx,cz)=(spawn[0].div_euclid(16),spawn[2].div_euclid(16));
    let base=(cx-4,cz-4);
    let mut columns=Vec::new();
    for z in base.1..base.1+8 {for x in base.0..base.0+8 {
        let key=(x.div_euclid(32),z.div_euclid(32));
        let f=match files.entry(key){
            std::collections::hash_map::Entry::Occupied(e)=>e.into_mut(),
            std::collections::hash_map::Entry::Vacant(e)=>{
                let path=region.join(format!("r.{}.{}.mca",key.0,key.1));
                let file=match File::open(path){Ok(f)=>Some(f),Err(e) if e.kind()==std::io::ErrorKind::NotFound=>None,Err(e)=>return Err(e.into())};
                e.insert(file)
            }
        };
        if let Some(f)=f {
            let got=read_column(f,x,z,&mut names).with_context(||format!("Chunk {x}, {z}"))?;
            if let Some(c)=got {columns.push(c);}
        }
    }}
    ensure!(columns.iter().any(|c|c.x==cx&&c.z==cz),"No complete chunk at Java spawn");
    let mut biome_names=vec![String::new();names.len()+1];
    for (name,id) in names {biome_names[id as usize]=name;}
    Ok(Snapshot{name,spawn,angle,origin:[base.0*16,base.1*16],zoom_seed:seed.map(crate::biome_color::zoom_seed),biome_names,columns})
}
pub fn discover()->Vec<(String,PathBuf)>{
    let root=std::env::var_os("MC_JAVA_SAVES").map(PathBuf::from).or_else(||
        if cfg!(windows){std::env::var_os("APPDATA").map(|p|PathBuf::from(p).join(".minecraft/saves"))}
        else {std::env::var_os("HOME").map(|p|PathBuf::from(p).join(".minecraft/saves"))});
    let Some(entries)=root.and_then(|p|std::fs::read_dir(p).ok()) else{return Vec::new()};
    let mut worlds=entries.flatten().take(512).filter_map(|entry|{
        let path=entry.path();
        metadata(&path).ok().map(|(name,_,_,_)|(name,path))
    }).collect::<Vec<_>>();
    worlds.sort();
    worlds
}

#[test]
#[ignore = "requires Java RegionFile/PalettedContainer fixture"]
fn original_java_region() {
    let dir = std::env::var("MC_SAVE_FIXTURE").unwrap();
    let map = open(Path::new(&dir)).unwrap();
    assert_eq!(map.name, "Java мир 🌳");
    assert_eq!(map.spawn, [-1, 66, 33]);
    assert_eq!(map.angle, [90., 12.]);
    assert_eq!(map.zoom_seed,Some(crate::biome_color::zoom_seed(9001)));
    let column = map.columns.iter().find(|c| (c.x,c.z)==(-1,2)).unwrap();
    assert_eq!(column.sections[0].blocks, vec![1;4096]);
    assert!(column.sections[1].blocks.is_empty());
    let cells = std::fs::read_to_string(Path::new(&dir).join("section.txt")).unwrap();
    let ids = cells.lines().map(|n|n.parse::<u32>().unwrap()).collect::<Vec<_>>();
    assert_eq!(column.sections[8].blocks, ids);
    assert_eq!(&column.sections[9].blocks[..4], &[9, 10, 10, 9]);
    assert!(column.sections[9].blocks[256..].iter().all(|&id|id==0));
    let samples=column.sections[9].biomes.iter().map(|&id|map.biome_names[id as usize].as_str()).collect::<Vec<_>>();
    assert_eq!(samples.len(),4096);
    assert_eq!(column.sections[7].biomes.len(),64);
    assert_eq!([samples[0],samples[4],samples[8],samples[12]],["minecraft:plains","minecraft:badlands","minecraft:swamp","minecraft:dark_forest"]);
}

#[test]
#[ignore = "requires Java block state registry fixture"]
fn all_original_registry_states_and_defaults() {
    let dir = std::env::var("MC_SAVE_FIXTURE").unwrap();
    let rows = std::fs::read_to_string(Path::new(&dir).join("states.txt")).unwrap();
    let mut count=0;
    for row in rows.lines() {
        let mut f=row.split_whitespace();
        let id=f.next().unwrap().parse::<u32>().unwrap();
        let name=f.next().unwrap();
        let mut props=Fields::new();
        if let Some(fields)=f.next() {
            for pair in fields.split(','){
                let (k,v)=pair.split_once('=').unwrap();
                props.insert(k.to_owned(),Tag::Str(v.to_owned()));
            }
        }
        assert_eq!(state(name,Some(&props)).unwrap(),id,"{row}");
        count+=1;
    }
    assert_eq!(count,37_840);
}

#[test]
fn rejects_truncated_region_without_reads_past_end() {
    let mut data=vec![0;8192];
    data[..4].copy_from_slice(&0x201u32.to_be_bytes());
    assert!(read_column(&mut std::io::Cursor::new(data),0,0,&mut HashMap::new()).is_err());
}

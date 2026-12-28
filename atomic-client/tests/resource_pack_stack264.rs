#![cfg(feature="candidate-pack-stack264")]
use atomic_client::resource_packs::{Key,LocalPack,PackStatus,selection264::*};
use image::{ImageFormat,Rgba,RgbaImage};use std::{io::{Cursor,Write},path::Path};use zip::{write::SimpleFileOptions,ZipWriter};
const META:&[u8]=br#"{"pack":{"description":"synthetic local test","min_format":[104,0],"max_format":[104,0]}}"#;
const COAL:&str="assets/minecraft/textures/block/coal_ore.png";const STICK:&str="assets/minecraft/textures/item/stick.png";
fn image(v:u8)->Vec<u8>{let mut a=Cursor::new(Vec::new());RgbaImage::from_pixel(32,32,Rgba([v,5,39,255])).write_to(&mut a,ImageFormat::Png).unwrap();a.into_inner()}
fn folder(p:&Path,entries:&[(&str,Vec<u8>)]){std::fs::create_dir_all(p).unwrap();std::fs::write(p.join("pack.mcmeta"),META).unwrap();for (k,v) in entries{let f=p.join(k);std::fs::create_dir_all(f.parent().unwrap()).unwrap();std::fs::write(f,v).unwrap();}}
fn zipped(p:&Path,entries:&[(&str,Vec<u8>)]){let mut z=ZipWriter::new(std::fs::File::create(p).unwrap());for(k,v)in std::iter::once(("pack.mcmeta",META)).chain(entries.iter().map(|(k,v)|(*k,v.as_slice()))){z.start_file(k,SimpleFileOptions::default()).unwrap();z.write_all(v).unwrap();}z.finish().unwrap();}
fn byte(p:&LocalPack,k:Key)->u8{p.image(k).unwrap().get_pixel(7,8).0[0]}
#[test]fn arbitrary_zip_and_folder_top_wins_per_file_with_fallback_and_no_asset_modification(){
 let tmp=tempfile::tempdir().unwrap();let d=tmp.path();folder(&d.join("Тест лес"),&[(COAL,image(151))]);zipped(&d.join("Lower.zip"),&[(COAL,image(77)),(STICK,image(48))]);
 std::fs::write(d.join("readme.txt"),"untouched").unwrap();
 let untouched=std::fs::read(d.join("Lower.zip")).unwrap();
 let available=discover(d).unwrap();assert_eq!(available.len(),2);
 let names=vec!["Тест лес".into(),"Lower.zip".into()];let p=selected(d,&names).unwrap();assert_eq!(p.status,PackStatus::Partial);assert_eq!((byte(&p,Key::CoalOre),byte(&p,Key::Stick)),(151,48));
 let p=selected(d,&[names[1].clone(),names[0].clone()]).unwrap();assert_eq!(byte(&p,Key::CoalOre),77);
 assert_eq!(selected(d,&[]).unwrap().status,PackStatus::Missing);assert!(selected(d,&["Lower.zip".into(),"Lower.zip".into()]).is_err());assert!(selected(d,&["absent.zip".into()]).is_err());
 assert_eq!(std::fs::read(d.join("Lower.zip")).unwrap(),untouched);
}
#[test]fn packages_are_local_children_and_folders_do_not_follow_nonordinary_entries(){
 let tmp=tempfile::tempdir().unwrap();let d=tmp.path();folder(&d.join("ordinary"),&[(COAL,image(2))]);
 for name in ["","..",".hidden","../ordinary","nested/ordinary",r"C:\path",r"a\b", "bad\nname"]{assert!(selected(d,&[name.into()]).is_err(),"{name:?}");}
 #[cfg(unix)]{
 use std::os::unix::fs::symlink;let outside=tempfile::tempdir().unwrap();
 folder(outside.path(),&[(COAL,image(90))]);symlink(outside.path(),d.join("link")).unwrap();
 assert!(!discover(d).unwrap().iter().any(|e|e.name=="link"));assert!(selected(d,&["link".into()]).is_err());
 let p=d.join("inside");folder(&p,&[]);symlink(outside.path().join("assets"),p.join("assets")).unwrap();let safe=selected(d,&["inside".into()]).unwrap();assert!(safe.image(Key::CoalOre).is_none());
 }
}

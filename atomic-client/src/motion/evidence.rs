//! Feature-only ordinary renderer exercise. Isolated fixture, no release output,
//! profile access or injected shots presented as keyboard/mouse evidence.
use super::*;
use crate::{ClientView,app,movement::Player,render_assets::{GpuArt,ArtInput},survival::{Mining,Survival},survival_app::{dry_grounded,ordinary_target}};
use macroquad::prelude::*;
use std::{fs,path::Path};

pub async fn capture(out:&Path)->Result<(),crate::Failure>{
    fs::create_dir_all(out)?;
    let art=GpuArt::new(&ArtInput::default(),None);
    let view=ClientView{fov_degrees:70,..Default::default()};
    next_frame().await;
    if screen_width() as i32 != 640 || screen_height() as i32 != 360 {return Err("unexpected native framebuffer size".into());}
    for track in [Track::Integration,Track::Donor,Track::Authored] {
        let trackname=format!("{track:?}"); let folder=out.join(&trackname); fs::create_dir_all(&folder)?;
        let mut json=Vec::new();
        for (name,frames) in [("walk-stop",56),("bare-hit",22),("held-dig-switch",172),("view-wall",45),("profile-walk",96)] {
            let mut world=Survival::starter_world();
            let mut state=Survival::new();
            let mut player=Player::spawn(&world);
            if name=="held-dig-switch" {state.slots[1]=Some(crate::survival::Stack{item:Item::WoodenPickaxe,count:1,wear:0});}
            // Asymmetric original synthetic UV marker for the local profile renderer, not a donor/user texture.
            let diagnostic_skin=(name=="profile-walk").then(||
                ::image::RgbaImage::from_fn(64,64,|x,y| {
                    let overlay=(y<16 && x>=32) || (32..48).contains(&y) || (y>=48 && !(16..48).contains(&x));
                    if overlay {return ::image::Rgba([0,0,0,0]);}
                    let k=((x/2+y/2)%2*35) as u8;
                    let col=match (x,y) {(0..=31,0..=15)=>[232,167+k,83],(40..=55,16..=31)=>[234,60+k,57],
                        (32..=47,48..=63)=>[79,116+k,227],(0..=15,16..=31)=>[44,108+k,118],
                        (16..=31,48..=63)=>[107,89+k,166],_=>[61,135+k,147]};
                    ::image::Rgba([col[0],col[1],col[2],255])
                }));
            let mut avatar=Avatar::new(diagnostic_skin.as_ref());
            let mut meshes=app::mesh(&world,&art);
            let mut changed=0; let mut first_pick=0;
            let mut motion=Motion::new(player.position(),0.,-0.55,None);
            motion.track=track;
            let clip=folder.join(name); fs::create_dir_all(&clip)?;
            for f in 0..frames {
                let whole=f%2==0;
                let pitch: f32=if name=="bare-hit" {1.1} else {-0.55};
                let look=vec3(0.,pitch.sin(),-pitch.cos());
                if (name=="walk-stop" || name=="profile-walk") && whole {player.tick_ordinary(&world,if f<if name=="profile-walk"{64}else{24} {Vec3::X} else {Vec3::ZERO},false,0.05);}
                let feet=player.position();
                let grounded=dry_grounded(&player,&world);
                let eye=player.eye();
                let target=ordinary_target(&world,eye.to_array().map(f64::from),look.to_array().map(f64::from)).map(|x|x.cell);
                let mut in_hand=None;
                let mut view_n=0;
                let mut action=Action::Idle;
                if name=="bare-hit" && f==4 { if target.is_some(){return Err("fixture expected genuine miss".into())}; action=Action::Miss; }
                if name=="held-dig-switch" {
                    // Authoritative, real half-second empty hand → item swap through the selected slot.
                    let slot=if f<14 {0} else {1}; in_hand=state.slots[slot].map(|s|Held::Stack(s.item));
                    if f>=4 && changed==0 {
                        match state.mine_with_grounded(&mut world,target,true,slot,u16::from(whole),grounded) {
                           Mining::Progress(..)=>action=Action::Mining,
                           Mining::Broken=>{action=Action::Broken;changed+=1;meshes=app::mesh(&world,&art);},
                           _=>{}
                        }
                    }
                    if changed>0 && whole {first_pick+=state.pickup(feet.to_array(),1);}
                }
                if name=="view-wall" {
                    view_n=match f {0..=4|40..=44=>0,5..=25=>1,_=>2};
                    if f==12 || f==18 {
                        let wall=[feet.x.floor() as i32, (feet.y+1.).floor() as i32,feet.z.floor() as i32+if f==12{2}else{1}];
                        assert!(world.set(wall,true)); meshes=app::mesh(&world,&art);
                    }
                }
                if name=="profile-walk" {view_n=if f<32{1}else if f<64{2}else{0};}
                avatar.evidence_view(view_n);
                let pose=motion.advance(Input{feet,yaw:0.,pitch,flying:false,grounded,active:true,held:in_hand,action,ticks:u16::from(whole),alpha:if whole{0.}else{0.5}});
                let (camera,first)=avatar.camera(&world,pose,view,eye,look);
                clear_background(Color::from_rgba(110,150,178,255));
                set_camera(&camera); for m in &meshes {draw_mesh(m);}
                avatar.draw(pose,&art,first); set_default_camera();
                let img=get_screen_data();
                img.export_png(clip.join(format!("{f:03}.png")).to_str().unwrap());
                json.push(serde_json::json!({"case":name,"frame":f,"track":trackname,"feet":feet.to_array(),"camera":camera.position.to_array(),"first":first,"target":target,"action":format!("{action:?}"),"breaks":changed,"pickup":first_pick,"held":format!("{:?}",pose.held),"progress":pose.swing,"lower":pose.lower,"matrix":pose.grip.to_cols_array()}));
                next_frame().await;
            }
            if name=="held-dig-switch" && (changed!=1||first_pick!=1){return Err(format!("wrong real outcome: breaks={changed}, pickup={first_pick}").into());}
        }
        fs::write(folder.join("frames.json"),serde_json::to_vec(&json)?)?;
    }
    Ok(())
}

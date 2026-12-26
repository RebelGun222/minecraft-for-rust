//! Original Atomic world scenery baked once in the full normal terrain renderer.
//! No world generation, saves, outside resources, gameserver or network on title.
use macroquad::prelude::*;
use std::cell::OnceCell;

thread_local! { static PAN: OnceCell<Texture2D> = const { OnceCell::new() }; }

/// Read a wrapped portion of the cylindrical panorama; avoid stretching it in
/// ultrawide and portrait windows. x/width in source pixels; draw with one or
/// two quads so a GPU repeat-mode default cannot make the seam flicker.
fn slices(x:f32, width:f32, full:f32)->[(f32,f32);2] {
    let x=x.rem_euclid(full);
    let first=width.min(full-x);
    [(x,first),(0.,width-first)]
}

pub(crate) fn draw() {
    let w=screen_width().max(1.); let h=screen_height().max(1.);
    clear_background(Color::from_hex(0x202632));
    PAN.with(|p|{
        let texture=p.get_or_init(||{
            let t=Texture2D::from_file_with_format(
                include_bytes!("../../assets/atomic-title-landscape.png"),
                Some(ImageFormat::Png));
            t.set_filter(FilterMode::Linear);t
        });
        let full=texture.width(); let source_h=texture.height();
        let visible_w=(source_h*w/h).clamp(full*0.11,full*0.60);
        let source_slice_h=(visible_w*h/w).min(source_h);
        // Slow drift, not rapid orbit: labels and hit targets remain stationary.
        let x=(full*0.14+(get_time()%3600.) as f32*(full/360.0)).rem_euclid(full);
        let pieces=slices(x,visible_w,full);
        let mut cursor=0.;
        for (sx,sw) in pieces {
            if sw==0. {continue}
            let dw=sw*w/visible_w;
            draw_texture_ex(texture,cursor,0.,WHITE,DrawTextureParams{
                dest_size:Some(vec2(dw,h)), source:Some(Rect::new(sx,(source_h-source_slice_h)*0.55,sw,source_slice_h)),..Default::default()
            });
            cursor+=dw;
        }
    });
    draw_rectangle(0.,0.,w,h,Color::new(0.052,0.052,0.085,0.35));
    // Small top/bottom scrims for legible white headings, controls and footer.
    for i in 0..16 {
        let k=1.-i as f32/16.;let band=(h*0.22/16.).max(1.);
        let c=Color::new(0.045,0.045,0.073,k*k*0.27);
        draw_rectangle(0.,band*i as f32,w,band+0.25,c);
        draw_rectangle(0.,h-band*(i+1) as f32,w,band+0.25,c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wrapped_portions_cover_entire_requested_view_with_no_cross_face_stretch() {
        for x in [-1.0_f32,0.,1248.,2517.,2559.,2561.] {
            for w in [320.,750.,1536.] {
                let parts=slices(x,w,2560.);
                assert!((parts[0].1+parts[1].1-w).abs()<0.01);
                for (p,n) in parts {assert!(p>=0. && n>=0. && p+n<=2560.0);}
            }
        }
    }
}

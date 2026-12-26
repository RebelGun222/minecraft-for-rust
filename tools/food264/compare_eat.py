"""Compare the actual MIT source Eat branch with the final donor and local port.
Usage: python tools/food264/compare_eat.py /path/to/donor-horizon-vitals /path/to/libglam-....rlib
Run with rustc available on PATH. The final comparative snippet exists only
in a temporary crate; never redistribute it as part of Atomic.
"""
import pathlib,re,subprocess,sys,tempfile
repo,glam=sys.argv[1:]
glam=pathlib.Path(glam).resolve()
root=pathlib.Path(__file__).resolve().parents[2]
path="crates/horizon-client/src/first_person.rs"
old="59dff1a36bb3a2308f120480e57a2e01c4ba1aae"
new="fdbb47cf967baeb810516332a19c79716f27cc39"
def excerpt(sha):
    text=subprocess.check_output(["git","-C",repo,"show",f"{sha}:{path}"],text=True)
    start=text.index("        let time = remaining - partial + 1.0;")
    end=text.index("        return eat * m;",start)+len("        return eat * m;")
    return text[start:end]
reference=excerpt(old)
assert reference==excerpt(new),"Eat donor branch changed!"
trig=r"""
mod horizon_core {
    pub mod jmath {
        pub fn pow(x:f64,y:f64)->f64{x.powf(y)}
    }
    pub mod geometry {pub mod trig {
        use std::sync::OnceLock;
        pub trait Mth {fn mcos(self)->f32;}
        impl Mth for f32 {fn mcos(self)->f32 {
            const SCALE:f64=10430.378350470453;
            static SINE:OnceLock<Box<[f32]>>=OnceLock::new();
            let sine=SINE.get_or_init(||(0..65536).map(|i|(i as f64/SCALE).sin() as f32).collect::<Vec<_>>().into_boxed_slice());
            sine[((f64::from(self)*SCALE+16384.) as i64&65535) as usize]
        }}
    }}
}
mod rustcraft {
    pub fn arm_offset(lower:f32)->glam::Mat4 {
        glam::Mat4::from_translation(glam::Vec3::new(0.56,-0.52-0.6*lower,-0.72))
    }
}
"""
port=(root/"atomic-client/src/motion/eat.rs").read_text().split("#[cfg(test)]",1)[0].replace("use macroquad::prelude::{Mat4,Vec3};","use glam::{Mat4,Vec3};")
with tempfile.TemporaryDirectory() as temp:
    d=pathlib.Path(temp)
    (d/"eat.rs").write_text(port)
    (d/"main.rs").write_text(trig+r"""
mod eat;
fn reference(remaining:f32,duration:f32,partial:f32,inverse_height:f32)->glam::Mat4 {
    use glam::{Mat4,Vec3};
    use horizon_core::geometry::trig::Mth;
    let invert=1.0;
    let pi=std::f32::consts::PI;
    let m=Mat4::from_translation(Vec3::new(invert*0.56,-0.52-inverse_height*0.6,-0.72));
"""+reference+r"""
}
fn main(){
    let mut cases=0;
    for total in [16,32]{
        for remaining in 1..total {
            for p in 0..=16 {
                for h in 0..=10 {
                    let (p,h)=(p as f32/16.,h as f32/10.);
                    let a=reference(remaining as f32,total as f32,p,h);
                    let b=eat::grip(remaining,total,p,h);
                    assert_eq!(a.to_cols_array().map(f32::to_bits),b.to_cols_array().map(f32::to_bits),"{} {} {} {}",remaining,total,p,h);
                    cases+=1;
                }
            }
        }
    }
    println!("{cases} bit-exact finite matrix cases, x86_64 native libm; final donor branch identical, not Java rendering");
}
""")
    exe=d/"compare"
    subprocess.run(["rustc","--edition=2024","-O","--extern",f"glam={glam}","-L",f"dependency={glam.parent}",str(d/"main.rs"),"-o",str(exe)],check=True)
    subprocess.run([str(exe)],check=True)

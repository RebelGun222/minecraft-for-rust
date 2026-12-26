"""Compare allowed exact pre-license MIT breathing excerpt with the exact
Horizon 26.4 result; final source extracted only into ephemeral test directory.
No Java/runtime or non-ordinary oxygen/effects claims.
"""
import pathlib, subprocess, tempfile, sys
root=pathlib.Path(__file__).resolve().parents[2]
repo=sys.argv[1]
old="59dff1a36bb3a2308f120480e57a2e01c4ba1aae"
new="fdbb47cf967baeb810516332a19c79716f27cc39"
path="crates/horizon-client/src/breathing.rs"
def source(commit):
    return subprocess.check_output(["git","-C",repo,"show",commit+":"+path]).decode()
def extract(src):
    start=src.index("/// One tick of breathing:")
    # Both snapshots end the first struct at the following blank line.
    stop=src.index("\n}\n", start)+3
    body=src[src.index("/// The air supply after"):src.index("#[cfg(test)]")]
    return src[start:stop]+"\n"+body
mit=extract(source(old))
vendored=(root/"third_party/horizon-vitals/breathing.rs").read_text()
assert vendored[vendored.index("/// One tick of breathing:"):]==mit
with tempfile.TemporaryDirectory() as d:
    d=pathlib.Path(d)
    (d/"old.rs").write_text(mit)
    (d/"new.rs").write_text(extract(source(new)))
    (d/"main.rs").write_text("""
mod old;mod new;
fn main(){
 let mut n=0;
 for air in -19..=300 {
  for wet in [false,true] {
   let (consume,refill)=(1,if wet{0}else{4});
   let a=old::apply(air,300,old::Breath{can_breathe:!wet,consume,refill});
   let b=new::apply(air,300,new::Breath{can_breathe:!wet,consume,refill});
   assert_eq!(a,b);n+=1;
  }
 }
 println!("{n} finite ordinary air transitions match exact Horizon 26.4; no Java runtime pairing.");
}
""")
    subprocess.run(["rustc","--edition=2024",str(d/"main.rs"),"-o",str(d/"compare")],check=True)
    subprocess.run([str(d/"compare")],check=True)

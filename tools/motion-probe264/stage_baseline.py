"""Stage only instrumentation in a disposable checkout of the exact baseline. Do not rewrite its renderer."""
from pathlib import Path
import sys, subprocess
ref="f36783575701bb8c0667b1aa1209c902522185a6"
proj=Path(sys.argv[1]).resolve(); src=Path(__file__).resolve().parents[2]; dst=proj/'atomic-client'; cur=src/'atomic-client'
assert subprocess.check_output(['git','-C',proj,'rev-parse','HEAD'],text=True).strip()==ref
assert not subprocess.check_output(['git','-C',proj,'status','--porcelain'])
def append(p,s):p.write_text(p.read_text()+s)
append(dst/'Cargo.toml','\n[features]\nmotion-evidence=[]\n\n[[example]]\nname="motion_capture"\nrequired-features=["motion-evidence"]\n')
(dst/'examples').mkdir(exist_ok=True)
(dst/'examples/motion_capture.rs').write_bytes((cur/'examples/motion_capture.rs').read_bytes())
append(dst/'src/lib.rs','\n#[cfg(feature="motion-evidence")] pub use motion::capture as capture_motion_evidence;\n')
append(dst/'src/motion.rs','\n#[cfg(feature="motion-evidence")] mod evidence;\n#[cfg(feature="motion-evidence")] pub use evidence::capture;\n')
s=(cur/'src/motion/evidence.rs').read_text()
def sub(old,new):
 global s
 assert s.count(old)==1,old
 s=s.replace(old,new)
sub('for track in [Track::Integration,Track::Donor,Track::Authored] {','for _ in 0..1 {')
sub('format!("{track:?}")','String::from("Actual_f367835")')
start=s.index('// Asymmetric original synthetic UV marker')
end=s.index('let mut meshes=app::mesh',start)
s=s[:start]+s[end:]
sub('motion.track=track;','')
sub('avatar.evidence_view(view_n);','let _requested_view_not_supported=view_n;')
sub('let (camera,first)=avatar.camera(&world,pose,view,eye,look);','let (camera,first)=(pose.camera(view,eye,look),true);')
sub('avatar.draw(pose,&art,first);','pose.draw_hand(&art);')
(dst/'src/motion/evidence.rs').write_text(s)

#!/usr/bin/env python3
"""Run exact pinned Rust excerpts outside Atomic. No crates or assets downloaded.

Point --sources at a folder with rc/ and vc/ under their pinned upstream paths.
Use an existing compiled glam 0.27 rlib from the client for --glam. Both donors
are MIT licensed. See THIRD-PARTY.txt for the notices and docs for revisions.
"""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

HASHES = {
    "rc/apps/client/src/hand.rs": "4ac459d7179ffeb0b40fcfcbabe85209413e593f852b637380a5224c7b0fe367",
    "rc/apps/client/src/camera.rs": "571af7a71f85f1d290bf24e2ff463d93ecc3b6459a03f42910f6c5400898b0c4",
    "rc/crates/rc-sim/src/arm_swing.rs": "20c7698f415bbaa720acd905c1226f95b54ddd029a8ce2bf008361f5e554cefa",
    "vc/src/app/hand.rs": "2f71fd5fea6c4b5afabdeb71451937d25132f939b546f5b22a9917ac703b35f7",
    "vc/src/camera.rs": "1ddbef5d74d4ccd9a30fb6c009f7e0468a22fd4548904219f18f2d5c136157d1",
    "vc/src/entity/player_model.rs": "cfa6548af485f7de77d090094f8b813e7e53b2f6db3f6b7f6791dced8e72134c"
}


def source(root, path):
    raw = (root / path).read_bytes()
    if hashlib.sha256(raw).hexdigest() != HASHES[path]:
        raise ValueError(f"upstream SHA-256 mismatch for {path}")
    lines = raw.decode("utf-8").splitlines(keepends=True)

    def cut(*ranges):
        return "\n".join("".join(lines[a - 1:b]) for a, b in ranges)
    return cut


def program(root):
    vc_walk = source(root, "vc/src/entity/player_model.rs")
    vc_hand = source(root, "vc/src/app/hand.rs")
    vc_camera = source(root, "vc/src/camera.rs")
    rc_hand = source(root, "rc/apps/client/src/hand.rs")
    rc_camera = source(root, "rc/apps/client/src/camera.rs")
    rc_arm = source(root, "rc/crates/rc-sim/src/arm_swing.rs")
    # Only adapt namespaces, item identity and the caller. The filters,
    # sampling, interpolation, matrices and two restart rules are extracted.
    return "\n".join([
        """#![allow(dead_code)]
use glam::{Mat4,Vec3};
use std::f32::consts::{PI,TAU};
mod entity { pub mod player_model { pub use crate::WalkAnimation; } }""",
        vc_walk((15, 73)),
        vc_camera((151, 157)),
        rc_hand((177, 193), (219, 226)),
        rc_arm((16, 41)),
        "fn rc_tilt(w: f32, b: f32) -> Mat4 { let mut tilt=Mat4::IDENTITY;",
        rc_camera((404, 407)),
        "tilt }",
        """mod primary {
type Item=u8;
mod voxelcraft { pub mod inventory { #[derive(Clone, Copy)] pub struct Stack {pub item:u8} } }""",
        vc_hand((8, 39), (68, 79), (97, 104), (119, 149), (185, 187)),
        """pub(super) fn sample(&self, part:f32) -> (u8,f32,f32) {
    let mut copy=self.clone();
    copy.tick_time=part*TICK;
    (copy.shown.unwrap_or(0),copy.equip(),copy.swing.map_or(0., |t|t/SWING_TIME))
}
} }""",
        r"""
fn main(){
    let mut walk=WalkAnimation::default();
    let mut hand=primary::HandAnim::default();
    hand.show_now(None);
    for tick in 0..24 {
        let moved: f32 = [0.,0.025,0.10,0.225,0.32,0.05,0.,0.][tick%8];
        let yaw: f32=[0.,0.18,0.43,2.95,-3.1,-1.0,0.31,0.][tick%8];
        let flying=(14..=17).contains(&tick);
        let grounded=!flying && !(4..=7).contains(&tick);
        walk.update(moved,0.05,yaw,flying);
        walk.update_bob(if grounded {moved.min(0.1)} else {0.});
        let item=match tick {0..=1|19..=23=>None, 2..=9=>Some(1u8),_=>Some(2)};
        hand.update(0.05,item,1.,None,false);
        let request=matches!(tick,0|1|2|3|4|5|6|9|16);
        let used=matches!(tick,7|18);
        if request {hand.swing();}
        if used {hand.item_used(false);}
        for alpha in [0.,0.25,0.5,0.875] {
            let (position,speed)=walk.sample(alpha);
            let phase=-(walk.walk_dist+(walk.walk_dist-walk.previous_walk_dist)*alpha);
            let bob=walk.previous_bob+(walk.bob-walk.previous_bob)*alpha;
            let tilt=bob_view(&walk,alpha);
            assert!(tilt.abs_diff_eq(rc_tilt(phase,bob),1e-6));
            let (shown,lower,swing)=hand.sample(alpha);
            let transform=arm_offset(1.,lower)*whack(1.,swing);
            let inputs=[tick as f32,moved,yaw,flying as i32 as f32,grounded as i32 as f32,
                item.unwrap_or(0) as f32,request as i32 as f32,used as i32 as f32,alpha];
            let values=[position,speed,walk.body_yaw,phase,bob,shown as f32,lower,swing];
            println!("[{:?},{:?},{:?},{:?}]",inputs,values,tilt.to_cols_array(),transform.to_cols_array());
        }
    }
    let mut arm=None;
    assert!(ArmSwing::start(&mut arm,6));
    let mut restart=Vec::new();
    for _ in 0..=8 {
        let mut attempt=arm;
        restart.push(ArmSwing::start(&mut attempt,6));
        arm=arm.and_then(ArmSwing::a_tick_later);
    }
    println!("{:?}",restart);
}""",
    ])


def run(sources, glam):
    with tempfile.TemporaryDirectory() as tmp:
        src = Path(tmp) / "motion.rs"
        out = Path(tmp) / "motion"
        src.write_text(program(sources))
        subprocess.run(["rustc", "--edition=2024", "--extern", f"glam={glam.resolve()}",
                        str(src), "-o", str(out)], check=True)
        rows = [json.loads(s) for s in subprocess.check_output([str(out)], text=True).splitlines()]
    if len(rows) != 97:
        raise ValueError("incomplete independent motion transcript")
    return {"inputs_sha256": HASHES, "rustcraft_restart": rows[-1], "samples": rows[:-1]}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--sources", type=Path, required=True)
    parser.add_argument("--glam", type=Path, required=True)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    result = run(args.sources, args.glam)
    if args.output:
        with args.output.open("x", encoding="utf-8", newline="\n") as f:
            f.write(json.dumps(result, separators=(",", ":")) + "\n")
    elif result != json.loads(Path(__file__).with_name("samples.json").read_text()):
        raise SystemExit("Different upstream samples. Inspect the actual difference.")
    print("96 VoxelCraft / Rustcraft samples, dual bob agreement within 1e-6")
    print("Rustcraft six-tick restart at offsets 0 to 8", result["rustcraft_restart"])

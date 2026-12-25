use atomic_client::{
    offsets264::{PositionEvidence, sample_at},
    shapes264::{Channel, Evidence, shapes},
};
use sha2::{Digest, Sha256};
#[test]
fn dynamic_boxes_agree_with_the_independently_run_go_code_even_at_negative_positions_and_overflow()
{
    // Produced by tools/kernel_probes/go_shapes264/golden_test.go, not by this Rust code.
    let mut hash = Sha256::new();
    let mut cases = 0;
    let mut origins = 0;
    for id in 0..37840 {
        for ch in [Channel::Outline, Channel::Collision] {
            let base = shapes().sample(id, ch).unwrap();
            if base.evidence != Evidence::NeedsWorldContext {
                continue;
            }
            for (x, z) in [
                (0, 0),
                (1, 1),
                (-1, 1),
                (-17, -16),
                (16, 15),
                (3680, 9568),
                (29_999_984, -29_999_984),
                (i32::MAX, i32::MIN),
                (i32::MIN, i32::MAX),
            ] {
                let got = sample_at(id, ch, [x, 27, z]).unwrap();
                assert_eq!(got.evidence, PositionEvidence::ReferencePositioned);
                assert_eq!(got.boxes, sample_at(id, ch, [x, -64, z]).unwrap().boxes);
                if (x, z) == (0, 0) {
                    assert_eq!(
                        got.boxes.as_ref(),
                        base.boxes,
                        "minestom origin {id} {ch:?}"
                    );
                    origins += 1
                }
                hash.update((got.boxes.len() as u64).to_le_bytes());
                for b in got.boxes.iter() {
                    for value in b.endpoints().into_iter().flatten() {
                        hash.update(value.to_bits().to_le_bytes());
                    }
                }
                cases += 1;
            }
        }
    }
    let digest = format!("{:x}", hash.finalize());
    assert_eq!(cases, 1458);
    assert_eq!(origins, 162);
    assert_eq!(
        digest,
        "88831bcec4c2e9cb3f74bf6105863c4a0735e0491b9e94d5b07e7a520e4a5727"
    );
}
#[test]
fn static_channels_borrow_existing_shapes_and_invalid_state_has_no_sentinel() {
    use std::borrow::Cow;
    let a = sample_at(0, Channel::Collision, [44, 12, -39]).unwrap();
    assert!(matches!(a.boxes,Cow::Borrowed(v) if v.is_empty()));
    assert_eq!(
        a.evidence,
        PositionEvidence::Static(Evidence::TwoStaticTables)
    );
    assert!(sample_at(37840, Channel::Outline, [0; 3]).is_none());
}

use super::*;
use crate::geometry::stairs::{self, Corner, Facing, Half};

#[test]
fn cube_outline_does_not_draw_internal_grid_lines() {
    let edge_pairs = outline(0xff);
    assert_eq!(edge_pairs.len(), 24);
    for (a, b) in edge_pairs {
        assert_eq!(a.into_iter().zip(b).filter(|(m, n)| m != n).count(), 1);
        assert!(
            a[1] != 1 || b[1] != 1,
            "no line on the middle horizontal plane"
        );
    }
}
#[test]
fn north_stair_has_an_actual_riser_at_center_height() {
    let shape = stairs::mask(Facing::North, Half::Bottom, Corner::Straight);
    let lines = outline(shape);
    assert!(
        lines
            .iter()
            .any(|(a, b)| a[2] == 1 && b[2] == 1 && a[1] == 2 && b[1] == 2)
    );
    assert!(
        lines
            .iter()
            .any(|(a, b)| a[2] == 1 && b[2] == 1 && a[1] == 1 && b[1] == 1)
    );
    assert!(
        !lines
            .iter()
            .any(|(a, b)| a[2] == 0 && b[2] == 0 && a[1] == 1 && b[1] == 1)
    );
}

#[test]
fn flat_full_blocks_keep_whole_quads_but_partial_neighbors_cut_real_faces() {
    let c = [0, 1, 0];
    let mut world = World::starter();
    assert!(world.place(c, crate::Material::Stone));
    let regular = rendered_quads(&world, c);
    assert_eq!(regular.len(), 5);
    assert!(
        regular
            .iter()
            .all(|(_, q)| q.iter().all(|p| p.iter().all(|v| *v != 1)))
    );
    let near = [1, 1, 0];
    assert!(world.put_stair(
        near,
        State {
            facing: Facing::North,
            half: Half::Bottom,
            corner: Corner::Straight
        }
    ));
    let cut = rendered_quads(&world, c);
    // The east face is no longer either hidden or a solid quad: north and lower quarters are covered.
    let east = cut
        .iter()
        .filter(|(face, _)| face.axis == 0 && face.positive)
        .collect::<Vec<_>>();
    assert_eq!(east.len(), 1);
    assert!(east[0].1.iter().all(|p| p[1] >= 1 && p[2] >= 1));
}

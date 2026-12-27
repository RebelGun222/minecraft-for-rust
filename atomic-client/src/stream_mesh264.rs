use std::collections::{BTreeMap, BTreeSet};

pub(crate) type Column = [i32; 2];
pub(crate) const WIDTH: i32 = 32;

pub(crate) fn affected_columns(cell: [i32; 3]) -> Vec<Column> {
    let mut columns = BTreeSet::new();
    for x in -1..=1 {
        for z in -1..=1 {
            columns.insert([(cell[0]+x).div_euclid(WIDTH), (cell[2]+z).div_euclid(WIDTH)]);
        }
    }
    columns.into_iter().collect()
}

pub(crate) struct ColumnMeshes<T> {
    pub ready: BTreeMap<Column,T>,
    pub pending: BTreeSet<Column>,
}
impl<T> Default for ColumnMeshes<T> {
    fn default()->Self { Self { ready:BTreeMap::new(), pending:BTreeSet::new() } }
}
impl<T> ColumnMeshes<T> {
    pub fn commit(&mut self, added:&[Column], removed:&[Column], remesh:&[Column]) {
        for col in removed {
            self.ready.remove(col);
            self.pending.remove(col);
        }
        self.pending.extend(added.iter().copied());
        self.pending.extend(remesh.iter().copied().filter(|col| !removed.contains(col)));
    }
    pub fn next(&mut self, near:Column)->Option<Column> {
        let col = self.pending.iter().copied().min_by_key(|col| {
            let d = |axis:usize| i64::from(col[axis])-i64::from(near[axis]);
            (d(0)*d(0)+d(1)*d(1), *col)
        })?;
        self.pending.remove(&col);
        Some(col)
    }
}
// Column coordinates and local AO use a one-cell horizontal halo.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn border_edit_includes_diagonal_ambient_occlusion_at_signed_corner() {
        assert_eq!(affected_columns([-32, 80, -1]), [[-2,-1],[-2,0],[-1,-1],[-1,0]]);
        assert_eq!(affected_columns([14, 80, 10]), [[0,0]]);
    }

    #[test]
    fn commit_preserves_unchanged_mesh_and_prioritizes_new_nearby_columns() {
        let mut queue = ColumnMeshes::default();
        queue.ready.insert([0,0], "unchanged");
        queue.ready.insert([-1,0], "retired");
        queue.ready.insert([1,0], "old border");
        queue.commit(&[[2,0],[2,1]], &[[-1,0]], &[[1,0],[2,0]]);
        assert_eq!(queue.next([2,1]),Some([2,1]));
        assert_eq!(queue.next([2,1]),Some([2,0]));
        assert_eq!(queue.next([2,1]),Some([1,0]));
        assert_eq!(queue.next([2,1]),None);
        assert_eq!(queue.ready.get(&[0,0]),Some(&"unchanged"));
        assert_eq!(queue.ready.get(&[-1,0]),None);
    }

    #[test]
    fn stale_pending_column_is_retired_before_it_can_build() {
        let mut queue = ColumnMeshes::<()>::default();
        queue.commit(&[[1,0]], &[], &[]);
        queue.commit(&[[2,0]], &[[1,0]], &[]);
        assert_eq!(queue.next([1,0]),Some([2,0]));
        assert_eq!(queue.next([1,0]),None);
    }
}

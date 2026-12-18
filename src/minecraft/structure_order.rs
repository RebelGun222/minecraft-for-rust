//! Java structure-reference visit order; independent of terrain and the launcher.
#![allow(dead_code)]
#[path="../../vendor/horizon-structure-order/long_set.rs"]
mod upstream;

/// Indices of first insertions, visited in Java fastutil set order.
pub(crate) fn first_insertion_order(keys:&[i64])->Vec<usize>{
    let mut seen=std::collections::HashSet::with_capacity(keys.len());
    let mut first=Vec::new();
    let mut unique=Vec::new();
    for (index,&key) in keys.iter().enumerate(){
        if seen.insert(key){first.push(index);unique.push(key);}
    }
    upstream::iteration_order(&unique).into_iter().map(|i|first[i]).collect()
}

#[test]
#[ignore="uses the pinned Java fastutil iteration-order oracle"]
fn structures_visit_references_in_original_fastutil_order(){
    let rows=std::fs::read_to_string(std::env::var_os("MC_LONG_SET_FIXTURE").unwrap()).unwrap();
    let (mut entries,mut visits)=(0,0);
    for (row,line) in rows.lines().enumerate(){
        let (input,expected)=line.split_once('\t').unwrap();
        let data:Vec<i64>=input.split(',').filter(|s|!s.is_empty()).map(|s|s.parse().unwrap()).collect();
        let expected:Vec<usize>=expected.split(',').filter(|s|!s.is_empty()).map(|s|s.parse().unwrap()).collect();
        let order=first_insertion_order(&data);
        assert_eq!(order,expected,"fastutil fixture row {row}");
        entries+=data.len();visits+=order.len();
    }
    assert_eq!((rows.lines().count(),entries,visits),(1182,323798,251027));
}

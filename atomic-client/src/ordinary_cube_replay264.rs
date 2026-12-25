//! Package-level smoke: measured through the same ordinary placement and mining
//! controller as gameplay. Spawns disposable prepared inventory, never player saves.
use crate::{
    BlockAt, Failure, World,
    catalog::catalog,
    shared_cubes::CubeRegistry,
    survival::{Mining, Stack, Survival},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

pub(crate) fn fingerprint() -> Result<Value, Failure> {
    let c = catalog();
    let mut keys: Vec<_> = CubeRegistry::embedded()
        .entries()
        .map(|x| x.java_key())
        .collect();
    keys.sort_unstable();
    let mut digest = Sha256::new();
    let (mut admit, mut deny) = (0u32, 0u32);
    let at = [2, 1, 5];
    let anchor = [2, 0, 5];
    for key in keys {
        let item = c.item_from_java(key).ok_or("missing cube item")?;
        let pick = c
            .item_from_java("minecraft:wooden_pickaxe")
            .ok_or("missing tool")?;
        let mut w = World::starter();
        let mut s = Survival::new();
        s.slots[0] = Some(Stack {
            item,
            count: 1,
            wear: 0,
        });
        s.slots[1] = Some(Stack {
            item: pick,
            count: 1,
            wear: 0,
        });
        let placed = s.place_against(&mut w, at, anchor, 0);
        if !placed {
            if w.solid(at) || s.count(item) != 1 {
                return Err(format!("refusal changed {key}").into());
            }
            deny += 1;
        } else {
            if !matches!(w.block_at(at),Some(BlockAt::Shared(x)) if x.java_key()==key)
                || s.count(item) != 0
            {
                return Err(format!("misplaced {key}").into());
            }
            if s.mine(&mut w, Some(at), true, 1, u16::MAX) != Mining::Broken
                || s.drops.len() != 1
                || (s.drops[0].item, s.drops[0].count) != (item, 1)
                || s.slots[1].is_none_or(|x| x.wear != 1)
                || w.solid(at)
            {
                return Err(format!("incorrect mining transaction for {key}").into());
            }
            let feet = at.map(|x| x as f32 + 0.5);
            if s.pickup(feet, 10) != 1 || s.pickup(feet, 10) != 0 || s.count(item) != 1 {
                return Err(format!("unbalanced pickup {key}").into());
            }
            admit += 1;
        }
        digest.update(key.as_bytes());
        digest.update(if placed {
            b"\tadmit\n".as_slice()
        } else {
            b"\tdeny\n".as_slice()
        });
    }
    Ok(
        json!({"admitted":admit,"denied":deny,"sha256":format!("{:x}",digest.finalize()),
              "inventory":"prepared; ordinary production controller, not fresh-world obtaining"}),
    )
}

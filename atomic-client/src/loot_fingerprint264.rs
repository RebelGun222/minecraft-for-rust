use crate::{
    loot_program264::{PlainTool, roll},
    loot264::{HarvestEligibility, Outcome},
    registry264::registry,
};
/// Explicit diagnostic only. Fingerprint actual executable plans (including
/// empty results) in stable state-ID order, so a packaged binary can be
/// compared to the independently pinned source-form reference.
pub(crate) fn ordinary_fingerprint() -> Result<serde_json::Value, String> {
    use sha2::{Digest, Sha256};
    let mut keys = std::collections::BTreeSet::new();
    let mut sha = Sha256::new();
    let (mut states, mut no_drop) = (0usize, 0usize);
    for id in 0..37840u16 {
        let (_, key) = registry().state_owner(id).ok_or("state registry gap")?;
        let out = roll(
            id,
            PlainTool::BareHand,
            HarvestEligibility::ConfirmedEligible,
        );
        let (item, count) = match out {
            Outcome::Drop { item, count } if count > 0 => (item, count),
            Outcome::NoDrop => {
                no_drop += 1;
                (String::from("-"), 0)
            }
            Outcome::Unsupported(reason) if reason == "unsupported whole loot table" => continue,
            other => return Err(format!("invalid admitted plan at {id}: {other:?}")),
        };
        sha.update(format!("{id}\t{key}\t{item}\t{count}\n").as_bytes());
        keys.insert(key);
        states += 1;
    }
    Ok(
        serde_json::json!({"tables":keys.len(),"states":states,"no_drop":no_drop,"sha256":format!("{:x}",sha.finalize())}),
    )
}

//! Scope: one normal horn's chosen instrument metadata. No sound or Java RNG claim.
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instrument {
    pub id: String,
}

pub(crate) fn valid_declared(known: &[String]) -> bool {
    known.len() <= 256
        && known
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            .len()
            == known.len()
        && known.iter().all(|id| {
            id.strip_prefix("minecraft:").is_some_and(|s| {
                !s.is_empty()
                    && s.len() <= 120
                    && s.bytes().all(|b| {
                        b.is_ascii_lowercase() || b.is_ascii_digit() || b"_./-".contains(&b)
                    })
            })
        })
}

pub(crate) fn valid_selection(options: &[String], known: &[String]) -> bool {
    !options.is_empty()
        && options.len() <= 64
        && options
            .iter()
            .map(String::as_str)
            .collect::<BTreeSet<_>>()
            .len()
            == options.len()
        && options.iter().all(|id| known.contains(id))
}

pub(crate) fn pick(
    host: &str,
    count: u16,
    options: &[String],
    known: &[String],
    draw: impl FnOnce(u64) -> u64,
) -> Result<Instrument, &'static str> {
    if host != "minecraft:goat_horn" || count != 1 {
        return Err("unsupported instrument host or stack");
    }
    if !valid_declared(known) || !valid_selection(options, known) {
        return Err("invalid or unregistered instrument choices");
    }
    let chosen = draw(options.len() as u64);
    let id = usize::try_from(chosen)
        .ok()
        .and_then(|i| options.get(i))
        .ok_or("selection out of bounds")?;
    Ok(Instrument { id: id.clone() })
}

#[cfg(test)]
#[path = "choose_instrument_tests.rs"]
mod tests;

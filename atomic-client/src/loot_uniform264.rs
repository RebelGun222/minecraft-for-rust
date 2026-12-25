//! Separate candidate V2 plain loot program engine. Source-derived from
//! VoxelCraft MIT af4618ba05e64ba59d168053767733027af32488; see
//! third_party/voxel-loot/README.md. Never calls an unknown provider, world,
//! enchantment, or a network. Old deterministic programs remain authoritative.
//! Every RNG operation is injected into a copied snapshot: the caller may
//! install the proposed RNG state only together with the complete edit.
use crate::{loot_program264::PlainTool, loot264::HarvestEligibility, registry264::registry};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::OnceLock};

const RAW: &[u8] = include_bytes!("../assets/loot-uniform-v2-26.4.json");
const MAX_PRODUCTS: usize = 512;
const MAX_ROLLS: u32 = 128;
const MAX_STEPS: u32 = 32768;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    Block,
    Chest,
    Entity,
    Fishing,
    Gift,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Asset {
    version: String,
    schema: String,
    silk_sha256: String,
    rows: Vec<Program>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Program {
    id: String,
    context: Kind,
    owner: Option<String>,
    sha256: String,
    modifiers: Vec<Modifier>,
    pools: Vec<Pool>,
}
// This plain-condition specialization intentionally keeps the v1 source file
// byte-for-byte unchanged (its exact SHA is a historical regression guard).
// It mirrors the scoped donor predicate behavior, using real 26.4 state IDs.
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Condition {
    Always,
    SurvivesExplosion,
    SilkTouch,
    State { properties: Vec<(String, String)> },
}
impl Condition {
    fn test_plain(&self, state: Option<u16>) -> Result<bool, String> {
        match self {
            Self::Always | Self::SurvivesExplosion => Ok(true),
            Self::SilkTouch => Ok(false),
            Self::State { properties } => {
                let id = state.ok_or("state-dependent test without confirmed state")?;
                let mut equal = true;
                for (p, v) in properties {
                    equal &= registry()
                        .state_property(id, p)
                        .ok_or("state property absent")?
                        == v;
                }
                Ok(equal)
            }
        }
    }
}

fn validate_tool(tool: PlainTool<'_>) -> Result<(), String> {
    match tool {
        PlainTool::Unknown => Err("unknown tool context".into()),
        PlainTool::BareHand => Ok(()),
        PlainTool::PlainItem(key) if key != "minecraft:air" && registry().item(key).is_some() => {
            Ok(())
        }
        PlainTool::PlainItem(_) => Err("unknown tool item".into()),
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Pool {
    test: Condition,
    rolls: Provider,
    entries: Vec<Entry>,
    modifiers: Vec<Modifier>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    test: Condition,
    weight: u32,
    kind: Choice,
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Choice {
    Empty,
    Item {
        item: String,
        modifiers: Vec<Modifier>,
    },
    Alternatives {
        children: Vec<Entry>,
    },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Provider {
    Constant { value: u16 },
    Uniform { min: u16, max: u16 },
}
#[derive(Debug, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
enum Modifier {
    SetCount { value: Provider, test: Condition },
    ExplosionDecay { test: Condition },
    FortuneOrePlain { test: Condition },
    FortuneUniformPlain { multiplier: u16, test: Condition },
    LimitCount { min: u16, max: u16, test: Condition },
}

static PROGRAMS: OnceLock<Result<BTreeMap<String, Program>, String>> = OnceLock::new();
fn programs() -> Result<&'static BTreeMap<String, Program>, String> {
    PROGRAMS
        .get_or_init(|| {
            use sha2::{Digest, Sha256};
            if format!("{:x}", Sha256::digest(RAW))
                != "c739c66a73270867fb5492b8e384741b5199ed7268f0084d09ae9b77cc93430e"
            {
                return Err("unapproved v2 asset bytes".into());
            }
            let file: Asset = serde_json::from_slice(RAW).map_err(|e| e.to_string())?;
            if file.version != "26.4"
                || file.schema != "atomic-loot-v2-264"
                || file.silk_sha256
                    != "83040d391fb384272844606e05ed7dc1e02d966e55e41c1c3ad2eb614c5f35f5"
                || file.rows.len() != 157
            {
                return Err("unexpected v2 source identity".into());
            }
            let mut out = BTreeMap::new();
            let mut counts = [0usize; 5];
            for p in file.rows {
                if p.sha256.len() != 64
                    || !p.sha256.bytes().all(|b| b.is_ascii_hexdigit())
                    || p.pools.len() > 16
                    || p.modifiers.len() > 16
                {
                    return Err("invalid v2 row".into());
                }
                let owner_valid = if p.context == Kind::Block {
                    p.owner.as_ref().is_some_and(|k| {
                        registry().block_id(k).is_some()
                            && p.id
                                == format!(
                                    "minecraft:blocks/{}",
                                    k.trim_start_matches("minecraft:")
                                )
                    })
                } else {
                    p.owner.is_none()
                        && p.id.starts_with(match p.context {
                            Kind::Chest => "minecraft:chests/",
                            Kind::Entity => "minecraft:entities/",
                            Kind::Fishing | Kind::Gift => "minecraft:gameplay/",
                            Kind::Block => unreachable!(),
                        })
                };
                if !owner_valid {
                    return Err("invalid program owner or context".into());
                }
                counts[match p.context {
                    Kind::Block => 0,
                    Kind::Chest => 1,
                    Kind::Entity => 2,
                    Kind::Fishing => 3,
                    Kind::Gift => 4,
                }] += 1;
                if out.insert(p.id.clone(), p).is_some() {
                    return Err("duplicate program".into());
                }
            }
            if counts != [62, 23, 52, 1, 19] {
                return Err("wrong v2 denominators".into());
            }
            Ok(out)
        })
        .as_ref()
        .map_err(Clone::clone)
}

/// Only a private copied RNG value is exposed to the calculation. A draw
/// function must touch only that value, never global/mutable shared state.
/// A bound is strictly positive and the result must be less than it.
type Draw<R> = fn(&mut R, u32) -> Result<u32, String>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Drop {
    pub(crate) item: String,
    pub(crate) count: u16,
}
#[derive(Debug)]
pub(crate) struct Plan<R> {
    drops: Vec<Drop>,
    next_rng: R,
    table_id: String,
    source_sha256: String,
}
impl<R> Plan<R> {
    /// Source receipt only for a host to log after actual successful commit.
    pub(crate) fn source(&self) -> (&str, &str) {
        (&self.table_id, &self.source_sha256)
    }

    pub(crate) fn drops(&self) -> &[Drop] {
        &self.drops
    }
    pub(crate) fn into_parts(self) -> (Vec<Drop>, R) {
        (self.drops, self.next_rng)
    }
}
struct Runner<R> {
    state: Option<u16>,
    rng: R,
    draw: Draw<R>,
    drops: Vec<Drop>,
    steps: u32,
    rolls: u32,
}
impl<R: Copy> Runner<R> {
    fn spend(&mut self, n: u32) -> Result<(), String> {
        self.steps = self.steps.checked_add(n).ok_or("step overflow")?;
        if self.steps > MAX_STEPS {
            Err("operation budget".into())
        } else {
            Ok(())
        }
    }
    fn ticket(&mut self, bound: u32) -> Result<u32, String> {
        self.spend(1)?;
        if bound == 0 || bound > i32::MAX as u32 {
            return Err("invalid RNG bound".into());
        }
        let n = (self.draw)(&mut self.rng, bound)?;
        if n >= bound {
            return Err("draw outside bound".into());
        }
        Ok(n)
    }
    fn number(&mut self, p: &Provider) -> Result<u16, String> {
        self.spend(1)?;
        match *p {
            Provider::Constant { value } if value <= 255 => Ok(value),
            Provider::Uniform { min, max } if min <= max && max <= 255 => {
                // Adaptation of donor number.rs Int::Uniform + mod.rs
                // checked_next_int. Same inclusive checked range; equal
                // bounds are not a generator call. Reversed ranges refused.
                if min == max {
                    return Ok(min);
                }
                let width = u32::from(max - min) + 1;
                Ok(min + self.ticket(width)? as u16)
            }
            _ => Err("invalid provider".into()),
        }
    }
    fn passes(&mut self, c: &Condition) -> Result<bool, String> {
        self.spend(1)?;
        c.test_plain(self.state)
    }
    // Same donor alternative short circuit: an Empty is a real choice,
    // condition failures alone cause the next alternative to be examined.
    fn expand<'a>(&mut self, e: &'a Entry, depth: u8) -> Result<Option<&'a Entry>, String> {
        if depth > 4 || e.weight == 0 || e.weight > 100000 {
            return Err("entry budget or weight".into());
        }
        if !self.passes(&e.test)? {
            return Ok(None);
        }
        match &e.kind {
            Choice::Alternatives { children } => {
                if children.is_empty() || children.len() > 16 {
                    return Err("alternative budget".into());
                }
                for c in children {
                    if let Some(row) = self.expand(c, depth + 1)? {
                        return Ok(Some(row));
                    }
                }
                Ok(None)
            }
            _ => Ok(Some(e)),
        }
    }
    fn pick<'a>(&mut self, entries: &'a [Entry]) -> Result<Option<&'a Entry>, String> {
        if entries.len() > 128 || entries.is_empty() {
            return Err("entry count".into());
        }
        let mut valid = Vec::new();
        let mut total = 0u32;
        for row in entries {
            if let Some(e) = self.expand(row, 0)? {
                total = total.checked_add(e.weight).ok_or("pool weight overflow")?;
                valid.push(e);
            }
        }
        match valid.len() {
            0 => Ok(None),
            1 => Ok(Some(valid[0])),
            _ => {
                // Adapted donor table.rs pool selector's subtracting ticket
                // scan. Selection failure must not default to index zero.
                let mut ticket = self.ticket(total)?;
                for e in valid {
                    if ticket < e.weight {
                        return Ok(Some(e));
                    }
                    ticket -= e.weight;
                }
                Err("ticket failed selection".into())
            }
        }
    }
    fn count<'a>(&mut self, modifiers: impl Iterator<Item = &'a Modifier>) -> Result<u16, String> {
        let mut n = 1u16;
        for m in modifiers {
            // In donor function.rs a zero count removes the Option<Stack>;
            // subsequent modifiers cannot resurrect it or consume draws.
            if n == 0 {
                break;
            }
            let test = match m {
                Modifier::SetCount { test, .. }
                | Modifier::ExplosionDecay { test }
                | Modifier::FortuneOrePlain { test }
                | Modifier::FortuneUniformPlain { test, .. }
                | Modifier::LimitCount { test, .. } => test,
            };
            if !self.passes(test)? {
                continue;
            }
            match m {
                Modifier::SetCount { value, .. } => n = self.number(value)?,
                Modifier::ExplosionDecay { .. } | Modifier::FortuneOrePlain { .. } => {}
                Modifier::FortuneUniformPlain { multiplier, .. } => {
                    // Original function.rs Formula::Uniform calls the random
                    // provider even at known Fortune zero (bound == 1).
                    // Distinct from OreDrops, which calls no RNG at level 0.
                    if *multiplier > 64 {
                        return Err("invalid multiplier".into());
                    }
                    n += self.ticket(1)? as u16;
                }
                Modifier::LimitCount { min, max, .. } => {
                    if min > max || *max > 255 {
                        return Err("invalid limits".into());
                    }
                    n = n.clamp(*min, *max);
                }
            }
        }
        Ok(n)
    }
    fn table(mut self, p: &Program) -> Result<Plan<R>, String> {
        for pool in &p.pools {
            if !self.passes(&pool.test)? {
                continue;
            }
            let rolls = u32::from(self.number(&pool.rolls)?);
            self.rolls = self.rolls.checked_add(rolls).ok_or("roll overflow")?;
            if self.rolls > MAX_ROLLS {
                return Err("roll budget".into());
            }
            for _ in 0..rolls {
                self.spend(1)?;
                let Some(e) = self.pick(&pool.entries)? else {
                    continue;
                };
                let Choice::Item { item, modifiers } = &e.kind else {
                    continue;
                };
                let cap = u16::from(
                    registry()
                        .item(item)
                        .ok_or("unknown emitted item")?
                        .stack_size,
                );
                if cap == 0 || item == "minecraft:air" {
                    return Err("invalid item".into());
                }
                let mut n =
                    self.count(modifiers.iter().chain(&pool.modifiers).chain(&p.modifiers))?;
                // Original donor push_reward splits at the item stack cap.
                // Keep ordered raw stacks; never carry or shuffle an inventory.
                while n > 0 {
                    if self.drops.len() >= MAX_PRODUCTS {
                        return Err("product budget".into());
                    }
                    let count = n.min(cap);
                    self.drops.push(Drop {
                        item: item.clone(),
                        count,
                    });
                    n -= count;
                }
            }
        }
        Ok(Plan {
            drops: self.drops,
            next_rng: self.rng,
            table_id: p.id.clone(),
            source_sha256: p.sha256.clone(),
        })
    }
}
fn stage<R: Copy>(
    p: &Program,
    state: Option<u16>,
    rng: R,
    draw: Draw<R>,
) -> Result<Plan<R>, String> {
    Runner {
        state,
        rng,
        draw,
        drops: vec![],
        steps: 0,
        rolls: 0,
    }
    .table(p)
}
/// Known plain only. Invalid context never silently succeeds as empty.
pub(crate) fn plan_block<R: Copy>(
    state: u16,
    tool: PlainTool<'_>,
    eligibility: HarvestEligibility,
    rng: R,
    draw: Draw<R>,
) -> Result<Plan<R>, String> {
    let (_, owner) = registry().state_owner(state).ok_or("unknown block state")?;
    let id = format!(
        "minecraft:blocks/{}",
        owner.trim_start_matches("minecraft:")
    );
    let p = programs()?.get(&id).ok_or("unsupported v2 whole table")?;
    if p.context != Kind::Block || p.owner.as_deref() != Some(owner) {
        return Err("wrong owner".into());
    }
    validate_tool(tool)?;
    match eligibility {
        HarvestEligibility::Unknown => Err("unknown harvest eligibility".into()),
        HarvestEligibility::ConfirmedIneligible => Ok(Plan {
            drops: vec![],
            next_rng: rng,
            table_id: p.id.clone(),
            source_sha256: p.sha256.clone(),
        }),
        HarvestEligibility::ConfirmedEligible => stage(p, Some(state), rng, draw),
    }
}
/// Source table evaluation only. Actual entity/container/event ownership,
/// absence of other contextual effects, and once-only delivery still require
/// a separately verified host. No production call site is installed here.
pub(crate) fn plan_nonblock<R: Copy>(
    id: &str,
    context: Kind,
    rng: R,
    draw: Draw<R>,
) -> Result<Plan<R>, String> {
    if context == Kind::Block {
        return Err("block context requires exact state and tool".into());
    }
    let p = programs()?.get(id).ok_or("unsupported v2 whole table")?;
    if p.context != context || p.owner.is_some() {
        return Err("wrong table context".into());
    }
    stage(p, None, rng, draw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    #[derive(Debug, Clone, Copy)]
    struct Tape {
        mode: u8,
        at: i32,
        value: i32,
        trace: [(u32, u32); 64],
        used: usize,
        fail: Option<usize>,
    }
    impl Tape {
        fn new(mode: u8, at: i32, value: i32) -> Self {
            Self {
                mode,
                at,
                value,
                trace: [(0, 0); 64],
                used: 0,
                fail: None,
            }
        }
        fn trace(&self) -> &[(u32, u32)] {
            &self.trace[..self.used]
        }
    }
    fn draw(t: &mut Tape, bound: u32) -> Result<u32, String> {
        if t.fail == Some(t.used) {
            return Err("injected generator failure".into());
        }
        let ticket = if t.used as i32 == t.at {
            u32::try_from(t.value).map_err(|_| "bad tape")?
        } else if t.mode == 0 {
            0
        } else {
            bound - 1
        };
        if t.used >= t.trace.len() {
            return Err("tape overflow".into());
        }
        t.trace[t.used] = (bound, ticket);
        t.used += 1;
        Ok(ticket)
    }
    fn run(p: &Program, state: i32, rng: Tape) -> Result<Plan<Tape>, String> {
        if p.context == Kind::Block {
            plan_block(
                state.try_into().unwrap(),
                PlainTool::PlainItem("minecraft:stone_pickaxe"),
                HarvestEligibility::ConfirmedEligible,
                rng,
                draw,
            )
        } else {
            plan_nonblock(&p.id, p.context, rng, draw)
        }
    }
    fn record(
        h: &mut Sha256,
        state: i32,
        mode: u8,
        at: i32,
        value: i32,
        t: &Tape,
        products: &[Drop],
    ) {
        let trace = t
            .trace()
            .iter()
            .map(|(bound, ticket)| format!("{bound}:{ticket}"))
            .collect::<Vec<_>>()
            .join(",");
        let products = products
            .iter()
            .map(|item| format!("{}:{}", item.item, item.count))
            .collect::<Vec<_>>()
            .join(",");
        h.update(format!("{state}|{mode}|{at}|{value}|{trace}|{products}\n").as_bytes());
    }

    #[test]
    fn exact_all_new_source_block_states_and_nonblock_tables_match_independent_tickets() {
        let expected: Value =
            serde_json::from_str(include_str!("../../tools/loot-uniform264/expected.json"))
                .unwrap();
        let programs = programs().unwrap();
        assert_eq!(programs.len(), 157);
        let mut totals = [0usize; 5];
        for p in programs.values() {
            let e = &expected["rows"][&p.id];
            assert!(e.is_object(), "missing independent table {}", p.id);
            let states: Vec<i32> = if let Some(owner) = &p.owner {
                (0..37840u16)
                    .filter(|s| {
                        registry()
                            .state_owner(*s)
                            .is_some_and(|(_, key)| key == owner)
                    })
                    .map(i32::from)
                    .collect()
            } else {
                vec![-1]
            };
            assert_eq!(
                states.len(),
                e["states"].as_u64().unwrap() as usize,
                "{}",
                p.id
            );
            let mut h = Sha256::new();
            let (mut cases, mut draws, mut products, mut max_trace) = (0, 0, 0, 0);
            for &state in &states {
                for mode in [0, 1] {
                    let (_, base) = run(p, state, Tape::new(mode, -1, -1)).unwrap().into_parts();
                    let mut variants = vec![(-1, -1)];
                    for (i, &(bound, ticket)) in base.trace().iter().enumerate() {
                        variants.extend(
                            (0..bound)
                                .filter(|v| *v != ticket)
                                .map(|v| (i as i32, v as i32)),
                        );
                    }
                    for (at, value) in variants {
                        let snapshot = Tape::new(mode, at, value);
                        let (output, t) = run(p, state, snapshot)
                            .unwrap_or_else(|e| panic!("{} state={state}: {e}", p.id))
                            .into_parts();
                        assert_eq!(snapshot.used, 0, "original state modified");
                        assert!(at < t.used as i32, "inconsistent variant");
                        record(&mut h, state, mode, at, value, &t, &output);
                        cases += 1;
                        draws += t.used;
                        products += output.len();
                        max_trace = max_trace.max(t.used);
                    }
                }
            }
            assert_eq!(
                format!("{:x}", h.finalize()),
                e["sha256"].as_str().unwrap(),
                "{}",
                p.id
            );
            for (name, actual) in [
                ("cases", cases),
                ("draws", draws),
                ("products", products),
                ("max_trace", max_trace),
            ] {
                assert_eq!(
                    actual,
                    e[name].as_u64().unwrap() as usize,
                    "{name} {}",
                    p.id
                );
            }
            totals[0] += states.len();
            totals[1] += cases;
            totals[2] += draws;
            totals[3] += products;
            if p.context == Kind::Block {
                totals[4] += states.len();
            }
        }
        assert_eq!(totals, [559, 12606, 126444, 69138, 464]);
    }

    #[test]
    fn all_admitted_uniform_ranges_including_each_integer_and_singletons_are_exact() {
        fn visit(v: &Value, out: &mut std::collections::BTreeSet<(u16, u16)>) {
            match v {
                Value::Object(m) => {
                    if m.get("op").and_then(Value::as_str) == Some("uniform") {
                        out.insert((
                            m["min"].as_u64().unwrap() as u16,
                            m["max"].as_u64().unwrap() as u16,
                        ));
                    }
                    for x in m.values() {
                        visit(x, out);
                    }
                }
                Value::Array(xs) => {
                    for x in xs {
                        visit(x, out)
                    }
                }
                _ => {}
            }
        }
        let mut intervals = std::collections::BTreeSet::new();
        visit(&serde_json::from_slice(RAW).unwrap(), &mut intervals);
        assert!(intervals.len() > 10);
        intervals.extend([(0, 0), (1, 1), (255, 255), (0, 255)]);
        for (min, max) in intervals {
            for expected in min..=max {
                let mut runner = Runner {
                    state: None,
                    rng: Tape::new(0, 0, i32::from(expected - min)),
                    draw,
                    drops: vec![],
                    steps: 0,
                    rolls: 0,
                };
                assert_eq!(runner.number(&Provider::Uniform { min, max }), Ok(expected));
                if min == max {
                    assert!(runner.rng.trace().is_empty());
                } else {
                    assert_eq!(
                        runner.rng.trace(),
                        &[(u32::from(max - min) + 1, u32::from(expected - min))]
                    );
                }
            }
        }
    }

    #[test]
    fn invalid_context_ticket_or_later_draw_never_publishes_any_prefix_or_rng() {
        let tape = Tape::new(0, -1, -1);
        let red = registry()
            .state_id("minecraft:redstone_ore", &[("lit", "true")])
            .unwrap();
        let eligible = HarvestEligibility::ConfirmedEligible;
        let tool = PlainTool::PlainItem("minecraft:stone_pickaxe");
        for bad in [
            plan_block(red, PlainTool::Unknown, eligible, tape, draw),
            plan_block(red, tool, HarvestEligibility::Unknown, tape, draw),
            plan_block(65535, tool, eligible, tape, draw),
            plan_block(
                registry().default_state("minecraft:stone").unwrap(),
                tool,
                eligible,
                tape,
                draw,
            ),
            plan_nonblock("minecraft:blocks/redstone_ore", Kind::Gift, tape, draw),
            plan_nonblock("minecraft:chests/ancient_city", Kind::Chest, tape, draw),
        ] {
            assert!(bad.is_err());
        }
        let no = plan_block(
            red,
            tool,
            HarvestEligibility::ConfirmedIneligible,
            tape,
            draw,
        )
        .unwrap();
        assert_eq!(no.drops(), &[]);
        assert!(no.into_parts().1.trace().is_empty());
        let bad = Tape::new(0, 0, 2); // redstone quantity width=2
        assert!(plan_block(red, tool, eligible, bad, draw).is_err());
        let mut after = Tape::new(0, -1, -1);
        after.fail = Some(1);
        // Fails after first valid draw when UniformBonusPlain requests its
        // bound-one ticket. Input tape remains unchanged.
        assert!(plan_block(red, tool, eligible, after, draw).is_err());
        assert_eq!(after.used, 0);
        // More than one prior successful output exists inside this genuine
        // chest when a later injected draw is denied; no prefix can escape.
        let id = "minecraft:chests/village/village_armorer";
        let normal = plan_nonblock(id, Kind::Chest, Tape::new(1, -1, -1), draw).unwrap();
        assert_eq!(normal.source().0, id);
        assert_eq!(normal.source().1, programs().unwrap()[id].sha256);
        let (output, committed) = normal.into_parts();
        assert!(output.len() >= 2 && committed.used >= 3);
        let mut chest = Tape::new(1, -1, -1);
        chest.fail = Some(committed.used - 1);
        assert!(plan_nonblock(id, Kind::Chest, chest, draw).is_err());
        assert_eq!(chest.used, 0);
        assert_eq!(tape.used, 0);
    }
}

//! Static shape channels at the reference sampling context. A camera-visibility
//! shape is NOT a rendered mesh, and a sampled box isn't position-sensitive parity.
use crate::{
    geometry::{Aabb, SlabKind},
    registry264::registry,
};
use serde::Deserialize;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Channel {
    Outline = 0,
    Collision = 1,
    Interaction = 2,
    Occlusion = 3,
    Camera = 4,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Evidence {
    TwoStaticTables,
    OneStaticTable,
    NeedsWorldContext,
}
#[derive(Deserialize)]
struct Property(f64, f64, f64, bool, Option<String>, bool);
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    version: String,
    boxes: Vec<Vec<[f64; 6]>>,
    patterns: Vec<[u16; 6]>,
    end_runs: Vec<[u16; 2]>,
    blocks: Vec<Property>,
    hardness_or_tool_disagreements: Vec<String>,
    disagreements: [usize; 2],
    first_disagreements: [Vec<u16>; 2],
}
pub struct Shapes {
    sets: Vec<Vec<Aabb>>,
    patterns: Vec<[u16; 6]>,
    states: Vec<u16>,
    props: Vec<Property>,
}
#[derive(Debug, PartialEq)]
pub struct Properties<'a> {
    pub hardness: f64,
    pub blast_resistance: f64,
    pub friction: f64,
    pub requires_tool: bool,
    pub item: Option<&'a str>,
    pub position_offset: bool,
}
#[derive(Debug)]
pub struct Sample<'a> {
    pub boxes: &'a [Aabb],
    pub evidence: Evidence,
}
impl Shapes {
    fn parse(raw: &[u8]) -> Result<Self, String> {
        let r: Raw = serde_json::from_slice(raw).map_err(|e| e.to_string())?;
        if r.version != "26.4"
            || r.blocks.len() != registry().counts()[1]
            || !r.hardness_or_tool_disagreements.is_empty()
            || r.first_disagreements[0].first() != Some(&46)
            || !r.first_disagreements[1].is_empty()
        {
            return Err("unreviewed registry/shape provenance".into());
        }
        let mut sets = Vec::with_capacity(r.boxes.len());
        for rows in r.boxes {
            let mut boxes = Vec::new();
            for [x, y, z, a, b, c] in rows {
                boxes.push(Aabb::new([x, y, z], [a, b, c]).ok_or("invalid shape box")?);
            }
            sets.push(boxes);
        }
        if r.patterns
            .iter()
            .any(|r| r[..5].iter().any(|&v| usize::from(v) >= sets.len()) || r[5] > 15)
        {
            return Err("invalid palette entry".into());
        }
        let mut states = Vec::with_capacity(registry().counts()[2]);
        for [end, p] in r.end_runs {
            let end = usize::from(end);
            if end <= states.len()
                || end > registry().counts()[2]
                || usize::from(p) >= r.patterns.len()
            {
                return Err("invalid shape run".into());
            }
            states.resize(end, p);
        }
        if states.len() != registry().counts()[2]
            || r.blocks.iter().any(|p| {
                !p.0.is_finite()
                    || !p.1.is_finite()
                    || !p.2.is_finite()
                    || p.4.as_deref().is_some_and(|k| registry().item(k).is_none())
            })
        {
            return Err("incomplete or incompatible physical data".into());
        }
        let discrepancies = std::array::from_fn(|i| {
            states
                .iter()
                .filter(|&&id| r.patterns[usize::from(id)][5] & (1 << i) == 0)
                .count()
        });
        if r.disagreements != discrepancies || discrepancies != [110, 0] {
            return Err("source parity report mismatch".into());
        }
        Ok(Self {
            sets,
            states,
            patterns: r.patterns,
            props: r.blocks,
        })
    }
    pub fn counts(&self) -> [usize; 4] {
        [
            self.props.len(),
            self.states.len(),
            self.patterns.len(),
            self.sets.len(),
        ]
    }
    pub fn properties(&self, key: &str) -> Option<Properties<'_>> {
        let p = self.props.get(usize::from(registry().block_id(key)?))?;
        Some(Properties {
            hardness: p.0,
            blast_resistance: p.1,
            friction: p.2,
            requires_tool: p.3,
            item: p.4.as_deref(),
            position_offset: p.5,
        })
    }
    pub fn sample(&self, state: u16, ch: Channel) -> Option<Sample<'_>> {
        let p = &self.patterns[usize::from(*self.states.get(usize::from(state))?)];
        let flag = p[5];
        let evidence = match ch {
            Channel::Outline if flag & 4 != 0 || flag & 1 == 0 => Evidence::NeedsWorldContext,
            Channel::Collision if flag & 8 != 0 || flag & 2 == 0 => Evidence::NeedsWorldContext,
            Channel::Outline | Channel::Collision => Evidence::TwoStaticTables,
            _ => Evidence::OneStaticTable,
        };
        Some(Sample {
            boxes: &self.sets[usize::from(p[ch as usize])],
            evidence,
        })
    }
    /// Only for an admitted singular shape. An empty set, or several boxes,
    /// is never silently replaced by solid bounds.
    pub(crate) fn single(&self, state: u16, ch: Channel) -> Option<Aabb> {
        let s = self.sample(state, ch)?;
        if s.evidence == Evidence::NeedsWorldContext {
            return None;
        }
        match s.boxes {
            [b] => Some(*b),
            _ => None,
        }
    }
}
pub fn shapes() -> &'static Shapes {
    static DATA: OnceLock<Shapes> = OnceLock::new();
    DATA.get_or_init(|| {
        Shapes::parse(include_bytes!("../assets/block-shapes-26.4.json"))
            .expect("pinned Atomic physical shapes")
    })
}
pub(crate) fn cobble_slab(kind: SlabKind, ch: Channel) -> Aabb {
    static IDS: OnceLock<[u16; 3]> = OnceLock::new();
    let ids = IDS.get_or_init(|| {
        ["bottom", "top", "double"].map(|v| {
            registry()
                .state_id(
                    "minecraft:cobblestone_slab",
                    &[("type", v), ("waterlogged", "false")],
                )
                .expect("verified slab")
        })
    });
    shapes()
        .single(
            ids[match kind {
                SlabKind::Bottom => 0,
                SlabKind::Top => 1,
                SlabKind::Double => 2,
            }],
            ch,
        )
        .expect("one known slab box")
}

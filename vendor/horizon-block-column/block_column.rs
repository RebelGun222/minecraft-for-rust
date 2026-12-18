//! MIT Horizon column placement with port-side world and provider types.
use super::{Allowed,FeatureWorld,IntProvider,InvalidBound,RandomSource,StateProvider};

#[derive(Clone, Debug)]
pub(crate) struct Layer {
    pub(crate) height: IntProvider,
    pub(crate) provider: StateProvider,
}
#[derive(Clone, Debug)]
pub struct BlockColumnFeature {
    layers: Vec<Layer>,
    step: [i32;3],
    allowed: Allowed,
    prioritize_tip: bool,
}
#[derive(Debug)]
pub enum BlockColumnError<E> {
    Random(InvalidBound),
    World(E),
    WorkLimit,
}
impl<E: std::fmt::Display> std::fmt::Display for BlockColumnError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Random(e) => e.fmt(f),
            Self::World(e) => e.fmt(f),
            Self::WorkLimit => f.write_str("block column work limit exceeded"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for BlockColumnError<E> {}
impl BlockColumnFeature {
    pub fn new(layers:Vec<Layer>,step:[i32;3],allowed:Allowed,prioritize_tip:bool)->Option<Self>{
        if layers.len()>8192 || !step.iter().all(|n|(-1..=1).contains(n)) ||
            step.iter().map(|n|n.abs()).sum::<i32>()!=1 {return None;}
        Some(Self{layers,step,allowed,prioritize_tip})
    }
    pub fn place<W: FeatureWorld>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
    ) -> Result<bool, BlockColumnError<W::Error>> {
        let mut heights = Vec::with_capacity(self.layers.len());
        let mut total = 0_i32;
        for layer in &self.layers {
            let height = layer
                .height
                .sample(random)
                .map_err(BlockColumnError::Random)?;
            total = total.wrapping_add(height);
            heights.push(height);
        }
        if total == 0 {
            return Ok(false);
        }
        let step = self.step;
        let advance = |p: [i32; 3]| std::array::from_fn(|i| p[i].wrapping_add(step[i]));
        let mut query_position = advance(origin);
        let mut budget = 1_048_576_usize;
        for index in 0..total {
            spend(&mut budget)?;
            if !self
                .allowed
                .test(world, query_position)
                .map_err(BlockColumnError::World)?
            {
                truncate(&mut heights, total, index, self.prioritize_tip);
                break;
            }
            query_position = advance(query_position);
        }
        let mut position = origin;
        for (layer, height) in self.layers.iter().zip(heights) {
            for _ in 0..height {
                spend(&mut budget)?;
                let state = layer
                    .provider
                    .choose(random)
                    .map_err(BlockColumnError::Random)?;
                world
                    .set_state(position, state, 2)
                    .map_err(BlockColumnError::World)?;
                position = advance(position);
            }
        }
        Ok(true)
    }
}
fn spend<E>(budget: &mut usize) -> Result<(), BlockColumnError<E>> {
    if *budget == 0 {
        return Err(BlockColumnError::WorkLimit);
    }
    *budget -= 1;
    Ok(())
}
fn truncate(heights: &mut [i32], total: i32, allowed: i32, prioritize_tip: bool) {
    let mut remove = total.wrapping_sub(allowed);
    for offset in 0..heights.len() {
        if remove <= 0 {
            break;
        }
        let index = if prioritize_tip {
            offset
        } else {
            heights.len() - 1 - offset
        };
        let count = heights[index].min(remove);
        remove = remove.wrapping_sub(count);
        heights[index] = heights[index].wrapping_sub(count);
    }
}

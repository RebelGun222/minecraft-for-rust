//! MIT Horizon randomized two-layer piles; world and provider interfaces are port adapters.
use super::{FeatureWorld, StateProvider, RandomSource, InvalidBound};

#[derive(Clone, Debug)]
pub struct BlockPileFeature {
    provider: StateProvider,
    dirt_path: u32,
}
#[derive(Debug)]
pub enum BlockPileError<E> {
    Random(InvalidBound),
    World(E),
    WorkLimit,
}
impl<E: std::fmt::Display> std::fmt::Display for BlockPileError<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Random(e) => e.fmt(f),
            Self::World(e) => e.fmt(f),
            Self::WorkLimit => f.write_str("block pile work limit exceeded"),
        }
    }
}
impl<E: std::error::Error + 'static> std::error::Error for BlockPileError<E> {}
impl BlockPileFeature {
    pub fn new(provider: StateProvider, dirt_path: u32) -> Self {
        Self { provider, dirt_path }
    }
    pub fn place<W: FeatureWorld>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        origin: [i32; 3],
    ) -> Result<bool, BlockPileError<W::Error>> {
        if origin[1] < world.min_y().wrapping_add(5) {
            return Ok(false);
        }
        let rx = 2 + random.next_int_bound(2).map_err(BlockPileError::Random)?;
        let rz = 2 + random.next_int_bound(2).map_err(BlockPileError::Random)?;
        let a = [
            origin[0].wrapping_sub(rx),
            origin[1],
            origin[2].wrapping_sub(rz),
        ];
        let b = [
            origin[0].wrapping_add(rx),
            origin[1].wrapping_add(1),
            origin[2].wrapping_add(rz),
        ];
        let min: [i32; 3] = std::array::from_fn(|i| a[i].min(b[i]));
        let sizes: [i32; 3] =
            std::array::from_fn(|i| a[i].max(b[i]).wrapping_sub(min[i]).wrapping_add(1));
        let count = sizes[0].wrapping_mul(sizes[1]).wrapping_mul(sizes[2]);
        let mut index: i32 = 0;
        // Native betweenClosed stops on equality, including overflowed counts.
        // Ordinary piles visit at most 98 cells; pathological boxes are bounded.
        while index != count {
            if index == 1_048_576 {
                return Err(BlockPileError::WorkLimit);
            }
            let quotient = index / sizes[0];
            let p = [
                min[0].wrapping_add(index % sizes[0]),
                min[1].wrapping_add(quotient % sizes[1]),
                min[2].wrapping_add(quotient / sizes[1]),
            ];
            index += 1;
            let dx = origin[0].wrapping_sub(p[0]);
            let dz = origin[2].wrapping_sub(p[2]);
            let distance = dx.wrapping_mul(dx).wrapping_add(dz.wrapping_mul(dz)) as f32;
            let threshold = random.next_float() * 10.0 - random.next_float() * 6.0;
            if distance <= threshold || f64::from(random.next_float()) < 0.031 {
                self.try_place(world, random, p)?;
            }
        }
        Ok(true)
    }
    fn try_place<W: FeatureWorld>(
        &self,
        world: &mut W,
        random: &mut impl RandomSource,
        p: [i32; 3],
    ) -> Result<(), BlockPileError<W::Error>> {
        if !world.is_empty(p).map_err(BlockPileError::World)? {
            return Ok(());
        }
        let below = [p[0], p[1].wrapping_sub(1), p[2]];
        let support = world.state_at(below).map_err(BlockPileError::World)?;
        let allowed = if support == self.dirt_path {
            random.next_boolean()
        } else {
            world.supports_up(below,support).map_err(BlockPileError::World)?
        };
        if allowed {
            let state = self.provider.choose(random).map_err(BlockPileError::Random)?;
            world.set_state(p, state, 260)
                .map_err(BlockPileError::World)?;
        }
        Ok(())
    }
}

# V2 Creative actual outline selection (separate local package)

Base `4.5` comes from the previously verified exact 26.4 Minestom player
attribute (`player_profile264.rs`); unmodified Creative adds `0.5` to blocks.
Independent exact Horizon final `fdbb47cf967baeb810516332a19c79716f27cc39`:
`crates/horizon-client/src/motion.rs` L858–885 uses additive modifier
`minecraft:creative_mode_block_range` +0.5 and distinct
`minecraft:creative_mode_entity_range` +2.0. `lan/reach.rs` L5–22 explicitly
reads live attributes with block defaults Survival4.5 / Creative5.0 and
entity defaults Survival3.0 / Creative5.0. `game.rs` L2869–2888 actual pick
clips against block outline then filters squared hit-point distance to block
range. `lan/guest.rs` L1828–1841 intentionally adds +1.0 server packet
validation tolerance; it is **not** the client target ray. This package uses
only numeric/source-reference facts, no code copied from final pin and no
Java application/JAR/media.

Normal V2 Creative now targets through Atomic's actual outline AABB provider
(the same `slab_practice::select` used by ordinary Survival), with 5.0 blocks
to the actual hit point, face-derived resident placement neighbor. A partial
slab's unoccupied half no longer intercepts the ray. V1/legacy Creative
keeps the old 6.0 voxel path; Survival remains 4.5. Native donor generic
block outlines are whatever the existing Atomic `World::shape` provider
supports: this is not exhaustive Java block shapes, fluid/entity reach, or
modifiers. No ordinary entity interaction is implemented by this package.

RED exact old dispatch: 0/2. A 5.01-distance signed cube was selected and
an empty upper half of a slab incorrectly blocked a valid farther cube.

GREEN exact optimized candidate: 4/4, 7.54s. Signed positive/negative cube
4.99/5.00 accepted and 5.01 rejected; the ray through the empty slab half
selects the actual farther cube. Far ±2049 lower slab top face accepts
4.99/5.00, rejects 5.01, and reports the actual upper face's placement
neighbor. Legacy 5.5-distance Creative voxel hit remains accepted.

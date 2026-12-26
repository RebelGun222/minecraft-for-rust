# Atomic Atelier Nature extension (64 px, nine tiles)

This is **new original art commissioned for Atomic**, not a replacement of the existing 207 embedded Atelier cards, and not an imported Minecraft or external texture pack. No official game's assets, or other third-party art, were used. The embedded 64px leaf tile is deliberately opaque; dark patterned foliage reads as a dense crown without artificial holes. The current procedural generator only has one LEAVES ID, so neither this art nor the renderer adds a second tree species.

## Source admission

The already-vendored jtbirdsell/voxelcraft terrain atlas remains an admitted MIT donor, pinned at 4ac206015d13bf7475ecbd3648a648ca767d7bae, with license notice in third_party/atomic-voxelgen/LICENSE-DONOR-MIT. Its procedural source produces native 16px tiles, so upscaling cannot satisfy the missing 64px artwork requirement. A search for compatible authored CC0/MIT material sets also turned up particle/VFX and prototype/blockout materials (RPicster/Godot-particle-and-vfx-textures and astrochili/blockout-textures), not a compatible 64px botanical set with exact silhouettes and matching detailed faceted outdoor art. No assets from those projects were downloaded or admitted.

The new sheet was created using only the existing original Atelier terrain sheet as its artistic reference, prompted for dense oak-like foliage, teal horizontal lake ripples and seven isolated ground-anchored botanical sprites (poppies, dandelions, meadow grass, fern, red mushroom, brown mushroom, sugar cane). The 1254×1254 sheet was sampled in nine equal cells and individually downsampled at 64×64 with alpha-weighted box sampling. Sprite alpha was binarized at 180/255, tiny isolated components (<15 pixels) were removed, and silhouettes re-centered horizontally with no side clipping and anchored to the ground, including shortened mushroom and dandelion cards. Colors were quantized to 5 bits/channel; poppy stems were hand-retouched and teal water lifted slightly to avoid muddy color after compositing. The final PNG is the checked-in source of truth, SHA-256 `5762e516a59d74134d1e1a3d94a4d2bd0a9bff836782ebc8c7f0c1448ce951b6`.

| Actual native block | Asset path |
|---|---|
| LEAVES | block/oak_leaves.png |
| WATER | block/water_still.png |
| POPPY | block/poppy.png |
| DANDELION | block/dandelion.png |
| TALL_GRASS | block/short_grass.png |
| FERN | block/fern.png |
| RED_MUSHROOM | block/red_mushroom.png |
| BROWN_MUSHROOM | block/brown_mushroom.png |
| SUGAR_CANE | block/sugar_cane.png |

The existing allowlist and shared texture resolver are used: exact explicit local art / eligible resource-pack PNGs take precedence over built-in original art, and the pinned 16px donor atlas remains available. Alpha cutouts retain the existing crossed planes and depth-tested silhouettes. Water gets a depth-tested translucent compositing pass after opaque scenery, gates, drops and third-person avatars, before the first-person arm / HUD with its existing sky reflection and ripple-vector shading retained; neighboring water faces are not emitted. Above-water dry objects with nearer depth occlude water; submerged objects are drawn first so the visible surface can tint those pixels. The pass sorts water mesh batches far-to-near, not every individual quad. Underwater views do not apply volumetric tint/fog or depth-dependent refraction; Fresnel is evaluated double-sided. This is not fluid flow, Beer-Lambert depth, terrain reflection, or night/weather parity. Legacy worlds do not enter either seeded shader pass.

No generation, registry IDs, collision, world save schema, HUD, held item, motion, inventory or original Atelier surfaces change. The tests check nine exact bindings, binary and ground-anchored cutouts, no empty leaf pixels, asset uniqueness, and local override precedence.

### Reuse of existing cutouts for carried items

The exact existing poppy, dandelion, short grass, fern, red mushroom, brown mushroom and sugar cane cutouts are also available to the ordinary hotbar, inventory, dropped-item sprite and held-item relief. No texture was redrawn. A valid explicit item texture takes precedence over a valid matching block override; otherwise the renderer uses the original embedded nature tile. The same item stack and block IDs retain their own gameplay meanings. Shelf mushroom and tall grass do **not** silently reuse a different species. The [complete registry item table](item-coverage.tsv) identifies the seven entries as `original-nature-cutout`; its coverage is a rendering inventory, not a claim that every registered item can be obtained.

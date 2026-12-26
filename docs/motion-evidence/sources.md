# Presentation candidate; not Java parity and not a release

Static comparison + renderer A/B/C in a separate verification feature. The public binary defaults to its existing authored presenter pending visual acceptance. The candidate does not read any JAR, use anyone's skin, fetch resources or change mining, damage, RNG or storage. No audio.

* Rustcraft, MIT option of MIT OR Apache-2.0, df6fcaf9f8bcbece87a9753be82a955343674b46: apps/client/src/hand.rs SHA256 4ac459d7179ffeb0b40fcfcbabe85209413e593f852b637380a5224c7b0fe367, lines 190–230, 565–570, 614–633 (right bare arm vs held item); apps/client/src/entity_render.rs SHA256 4a298f3a6bf528bcc5c3559660c88ecd7ada012521436d085d93d86a23d092e2 lines 6584–6616 (local arm, 0.1 rad Z, no entity scale).
* BrendanH18/VoxelCraft, MIT option, af4618ba05e64ba59d168053767733027af32488: src/entity/player_model.rs SHA256 cfa6548af485f7de77d090094f8b813e7e53b2f6db3f6b7f6791dced8e72134c, lines 330, 407–456, 540–652. Classic standing/walking right-handed biped, 32 px height × 0.9375/16; walk phase = position × 0.6662, legs ×1.4; grounded walk, empty swing, carried stack. Source attribution/licenses already included in THIRD-PARTY.txt. Atomic local forward -Z/opposite X, independent original pixels and renderer. Missing: slim selector, offhand, left-handed play, raised secondary layers, sneak/swim/glide/use-specific poses and comparison to an authorized Java runtime.
* Horizon pinned fdbb47cf967baeb810516332a19c79716f27cc39 keybinds.rs documents F5 perspective, F6 debugOptions in debug context. Normal Atomic binds F5 to remappable perspective; F6 alone no longer switches view. The debug-options screen itself is not implemented. Save ordinary via Pause → Save and Return; practice rooms retain legacy shortcuts until explicitly migrated. Old GUI suites that save via F5 are not evidence for the new contract.

## Direct donor candidate / native profile follow-up

Source base bac33519f840746ff46b8dd12aaaa8aa365ef9e6. Default B is enabled
only in this separate candidate pending approval; old A (formula from the old
game) and authored C are accessible at build-feature-only diagnostic input.
Standard carried stacks draw the item without a duplicate glove, matching the
Rustcraft held-stack branch. Empty-hand uses its full-arm stack and the same
64×64 PNG as the third-person model. An original Sienna Explorer skin with
ordinary face, sleeves and bare hands is supplied as a code-native UV asset,
not Mojang art; valid locally selected skin overrides it unchanged.
Rustcraft pinned df6fcaf9: apps/client/src/camera.rs SHA256
571af7a71f85f1d290bf24e2ff463d93ecc3b6459a03f42910f6c5400898b0c4
(lines 21–22, 306–354); app_camera.rs SHA256
4d721d249aa0180bf417bc6ab1362461df3a66fde47a5da4d5fc77a432577df3
(lines 95–110): default 70° FOV and 4-block third-person distance from eyes,
front reverses both yaw and pitch. User-saved FOV survives. Atomic reuses
conservative collision clearance, still falls back at room <= 0.78 rather than
showing through a wall; visual-only collision categories, camera-near body
clipping and full Java overlay/use/offhand/slim/pose compatibility are not
claimed. Existing collision geometry and storage are unchanged.

The native A/B/C driver creates the ordinary world through real input at
seed 2, mines the natural oak, crafts 4 planks, cycles perspectives, switches
between full/empty slots and reopens via saved named world. It also opens an
asymmetric, original diagnostic profile PNG. A/C compare historical same-world
presentation, not the separate original pre-worldgen f367835 footage. No
authorized Java runtime is available; no downloaded Java, paid skin, audio,
game executable or release artifact is included in this proof.

## Scoped first-person eating pose
The permitted MIT Horizon pre-relicense commit
59dff1a36bb3a2308f120480e57a2e01c4ba1aae has a ready first-person Eat transform
(first_person.rs blob 1dd53e52de19fb88ad1f6b5919b1037218a98b29, lines 64–82).
The corresponding final 26.4 commit fdbb47cf967baeb810516332a19c79716f27cc39
(file blob fb9b12cc5f14195ef28c9096309911d51826c27f) has the identical Eat
branch. Geometry and source/license receipts in third_party/horizon-vitals/ORIGIN.md.
The x86_64 comparator tools/food264/compare_eat.py tests 8,602 complete
finite Mat4 cases bit for bit against the extracted donor function, for the
actual 16/32-tick supported items and fractional ticks/equip heights.
This is source/numerical parity within the stated domain, NOT a Java client,
model, visual FOV/display or overall use parity claim.

The current B presenter now reads FoodUse's actual owned stack, remaining and
total ticks, plus the existing rendering partial. Its first frame has no
elapsed gameplay tick, so the held item remains at the prior idle transform;
the donor's remaining-minus-partial-plus-one branch only begins once a real
tick elapsed. No private animation timer or changes to consumption, input,
models, planted textures, third-person pose, equipment interpolation, idle,
attack swing, placement, F5 or legacy A/C. Use ends immediately on a cancel,
completion, non-active frame, wrong item or recovery flight. Existing equip
transition then displays the actual owned result. No added eating sleeve,
sound, particles, offhand or alternate unsupported use pose.

The native probe emits specifically after next_frame returns, and reports only
a visible first-person stack for which the existing sprite is actually loaded.
The GUI smoke's opt-in visual witness captures real before/mid/end frames in a
normally earned and consumed mushroom stew loop; a missing sprite cannot create
a passing visual receipt. The native frame comparison still needs execution on
the combined asset branch; no user or Java runtime evidence is claimed here.

## Raised local skin layers (classic geometry)

The existing VoxelCraft donor has a ready independent raised-box path, so this
does not invent a second biped. Primary source at exact MIT option commit
`af4618ba05e64ba59d168053767733027af32488`, path
`src/entity/player_model.rs`, SHA-256
`cfa6548af485f7de77d090094f8b813e7e53b2f6db3f6b7f6791dced8e72134c`:
`textured_box_grown` and `build_player` (lines 655–720, 828–850) copy the
base limb's posed transform and UV dimensions, offset its UV net to
[32,0], [16,32], [40,32], [48,48], [0,32], [0,48] in six-part order, and grow
the head by 0.5 pixel/side and the rest by 0.25 pixel/side. VoxelCraft's
`src/render/shaders/entity.wgsl` Git blob
`c74ea70ce32dc2e7c65a9cce0790c429759c02e1` (line 366) discards skin alpha
below 0.5. This is implemented with Atomic's existing independent box renderer,
unchanged face UV orientations and lighting, a small cutout depth-writing
pipeline, and precisely those donor offsets/thresholds. Unused UV corners are
not counted as a visible layer. A fully transparent outer layer is skipped
entirely; the existing default Sienna skin and old base-only profile use the
same base-alpha normalization as before, and no extra shader or draw.
The legacy 64×32 hat is independently raised; its mirrored arms/legs and
absence of additional layers are preserved. The same raised right sleeve uses
the same actual first-person arm transform. No movement, save, HUD, equipment,
held-item model, camera, avatar pose or default art changes.

The original diagnostic 64×64 PNG at
`tools/motion-probe264/diagnostic-raised-skin.png` is created by
`raised_skin_fixture.py` (PNG SHA-256 8c379fcc4c5f3a5380ae7f9b1d82b2090e58616c77686b0c708bf4907d3a512d) with six clearly distinct albedos, reserved base
windows, transparent cuff/hem, and rejected alpha=127 texels. It is not a
player asset or a sourced skin. The native witness `raised_skin_native.py EXE
OUT` imports the existing seed2 input driver to run both a base-only version
and the layered original through local profile loading, ordinary Play,
F5, oak mining, planks crafting, item/empty-state switch, save, reopen;
it examines actual captured 1000×680 client pixels for all six source colors,
a wider hat silhouette, transparent base windows, no subthreshold overlay
color, and the right sleeve in first-person before/after holding an item.
Run using the ordinary Windows CI Mesa and Ubuntu Xvfb environment.
No native GUI pass is implied by the CPU tests: both OSes must produce
`raised-skin-outcome.json` from this script for acceptance.

The same pinned donor actually implements slim geometry (player_model.rs
lines 265–279, 832–835, 865–868, tests 1531–1572). It narrows each arm to
three pixels on the classic asymmetric pivots and moves slim grip by half a
pixel. This is the suitable ready source for a separate explicitly selected
classic/slim profile mode; the current profile input has only a PNG and no
explicit model metadata. This layer patch intentionally keeps ordinary
classic geometry and does **not** guess slim from transparency or add a
profile UI selector; no slim compatibility claim yet. A model must be
explicitly selected and its 3px widths, UVs, first-person grip and profile
persistence must all be verified together before enabling it.

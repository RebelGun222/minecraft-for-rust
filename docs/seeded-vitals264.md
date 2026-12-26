# New seeded Survival vitals (bounded preview, not Java parity)
A newly created seed-backed Survival world has outer v17 / inner terrain v14
with optional `vitals`: health, food, saturation, exhaustion, timer and fall_distance.
An existing v17 without the field remains without the field; replacing between
vital-enabled and historical save variants is rejected. Historical 1–16 saves,
Creative and practice have no vitals. Validation rejects invalid ranges, and the
writer validates its snapshot before replacement. Fresh stats 20 HP / food 20 /
5 saturation are the actual MIT FoodData defaults, not display placeholders.

Runtime: accepted grounded nonsprint jumps incur 0.05 exhaustion (Horizon final
`crates/horizon-client/src/motion.rs` jump call); successful mining commits 0.005
once. This is the documented [Minecraft Wiki](https://minecraft.wiki/w/Food#Energy-intensive_actions) value per block broken, also independently documented for [Bedrock](https://github.com/MicrosoftDocs/minecraft-creator/blob/main/creator/Reference/Content/EntityReference/Examples/EntityComponents/minecraftComponent_exhaustion_values.md). The latter is not Java; neither source is a measured Java 26.4 client, and this numerical host hook was not located in the pinned Horizon mining path. Walking
does not invent hunger loss. Runtime food tick executes donor FoodData at the
existing 20 Hz accumulated tick clock. Normal difficulty, natural regeneration
on, fixed maximum HP of 20; starvation in donor logic stops at one HP on Normal.
The collision controller provides actual movement for dry fall distance,
damage floor(distance + 1e-6 - 3), matching final Horizon 26.4 formula
(`living_fall.rs` blob 3fa7744d0edb95b2f0ab868447c04eada5eb161c).
No fluid physics, armor, air, offhand or effects are simulated here. Wet falls,
recovery flight, and existing legacy void recovery are excluded, not claimed
equivalent. Ordinary dry lethal state records HP zero and stops movement and
mining, with an explicit unfinished-respawn notice. No inventory-dropping,
death screen, or respawn mechanics are claimed. Natural food acquisition and
eating are not connected: native leaves are not currently admitted by ordinary
mining, and no apple generation/drop or artificial feed has been introduced.
The combat math module is vendored and compared but not applied to this dry-fall
path (no equipped armor, melee, enchantments, etc.).

Evidence: unmodified seed 42 spawn and ordinary current camera yaw; 74 x 1/60s
right movement and landing at (-2.5,1,-0.049992032). 20 → 10 HP, food 20,
saturation 5 and exhaustion 0.1 at landing. Healing and saturation change
through actual donated ticks; ordinary jump and mining events tested separately.
A controlled temporary pose fixture eight blocks above generated dry spawn
tests exact fall and save/reopen; no user save touched. Compatibility regressions
include v17 missing vitals byte-identical rewrite, no retrofit, malformed health
and v16 injected-field rejection.
Donor comparisons and exact provenance: third_party/horizon-vitals/ORIGIN.md.
No Java or real Windows GUI comparison was done in this isolated worktree.

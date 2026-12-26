# Atomic: ordinary Title and World Selection contract (Java 26.4 target)

The machine-readable [control inventory](controls-title-worlds264.tsv) enumerates each
actual rendered control, hidden/removed legacy control, and intentionally omitted
Edit control. It is a clean-room contract about **behavior and relative order**, not a
claim of original pixel/layout equality or feature-complete Java Edition.

## Primary evidence and date/version scope

- [26.4 final official release](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4),
  UI section, lines 752–774 at audit time: menu icon order, gray hovered list-entry
  outline, edited keyboard navigation and Friends icon. This is evidence for
  feature/interaction changes, **not** a complete original screenshot.
- [26.2 final official release](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-2),
  Friends List section, lines 679–702 / UI 760–763: Title and pause Friends access,
  notification and first-use controls. Atomic has no Microsoft friends/Realms
  backend, so the known title analogs are disabled, never fake services.
- [Java 1.16 official Nether Update](https://www.minecraft.net/fr-ca/article/nether-update-java),
  lines 942–943: no available saves means Singleplayer goes directly to Create.
  The later exact-version donor independently confirms that route, Create's actual
  parent for Cancel/Escape, and return to Create after the last world goes away:
  [Horizon title.rs 1547–1563](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title.rs#L1547-L1563),
  [1659–1677](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title.rs#L1659-L1677),
  [1718–1727](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title.rs#L1718-L1727).
  A failed Atomic save scan remains an error, never silently interpreted as empty.
- [Java 1.19.4 final official release](https://feedback.minecraft.net/hc/en-us/articles/13987663727757-Minecraft-Java-Edition-1-19-4),
  lines 150–161: Game, World, More, the actual options and tab keyboard shortcuts;
  Experiments always resides under More, with the Game shortcut only in snapshots.
  The [earlier 23w05a](https://feedback.minecraft.net/hc/en-us/articles/12744145957901-Minecraft-Java-Edition-Snapshot-23w05a)
  lines 41–47 confirms base tabs, moves cheats to Game, and removes Edit's former
  import/export options. The final 1.19.4 is controlling, not a snapshot.
- [Java 1.13 final official release](https://feedback.minecraft.net/hc/en-us/articles/360007323492-Minecraft-Java-Edition-1-13-Update-Aquatic)
  documents Optimize World in Edit. Atomic has no compatible comprehensive
  upgrade pipeline, so the control is intentionally omitted.
- Official RU **labels only** independently checked against the 26.4 release
  manifest (release JSON SHA-1 prefix `939140a6`, asset index 36), RU locale object
  SHA-1 `6daa46d0e8f5cbaa19d34002cb291ffc48a2a220`,
  [official object](https://resources.download.minecraft.net/6d/6daa46d0e8f5cbaa19d34002cb291ffc48a2a220).
  This validates wording, not geometry. No JSON, original icon, original font,
  texture, JAR or screenshot has been added to the project. The English labels
  here are the corresponding donor/common UI control names, **not** an independently
  retrieved official EN asset index.

## Independent exact-version Rust reference, not Mojang source or binary

Pin: public [Horizon fdbb47cf967baeb810516332a19c79716f27cc39](https://github.com/horizon-rust/horizon/commit/fdbb47cf967baeb810516332a19c79716f27cc39),
the 26.4-final pin before the 26.4.1 transition. Read-only reference; no donor
source snippets are vendored by this change. Atomic retains original art and
its own component structure.

- [Title/Solo relative composition](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/preset_buttons.rs#L31-L235):
  3 central main rows, single centered row of 3 square icons (Friends, Language,
  Accessibility), then 2 equally sized Options/Quit buttons. No unrelated title
  controls. Solo search above a scrolling list, 2 wide footer buttons, then
  Edit/Delete/Re-create/Back.
  [Icon layout regression](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title.rs#L5246-L5297)
  checks this order independently. Horizon's join-by-code Friends implementation
  and mod buttons are donor-specific and not adopted.
- [Search layout and list](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/draw.rs#L462-L518),
  [case-insensitive name/folder matching](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title.rs#L1917-L1937).
  Atomic's real filtered result retains the original absolute save index; scroll
  moves one actual row through a four-row viewport. Off-viewport/filter-hidden
  selected identities are deliberately cleared in Atomic. The scroll thumb is
  informational; drag/pixel-continuous scrolling, world icons, double-click/row
  shortcut launch and every Java list keyboard gesture are not certified here.
- [Create widget groups](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/create_world.rs#L594-L731)
  plus [Name/Seed layout](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/create_world.rs#L928-L966).
  Actual Game contains Name, Mode, Difficulty, Commands; World Type and
  Customize share a row above Seed, Structures, Bonus Chest; More is Rules,
  Experiments, Data Packs. Footer Create/Cancel is common. Real seeded
  Survival/Creative only. Hardcore, difficulty variants, command support,
  alternate generators, game-rule/Data Pack settings, bonus chest and generation
  toggles are not implemented; their documented screen options are inert.
  Atomic intentionally labels fixed Normal/Default as fixed, not proof of Java's
  difficulty or world generator equivalence.
- [Edit/Delete composition](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/preset_buttons.rs#L265-L392),
  [Delete message](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title/draw.rs#L654-L673).
  Edit Name/Save/Cancel are implemented, while Reset Icon, Open World Folder,
  Make Backup, Open Backups Folder and Optimize are explicitly omitted until
  their capabilities exist. Delete's question, selected name and retention
  explanation are plain noninteractive text. Atomic Delete is a checked
  reversible metadata tombstone, not permanent filesystem deletion. The
  original relative Delete/Cancel placement is used; unarmed keyboard focus
  defaults to Cancel for safety. Re-create keeps validated seed and mode,
  generates a distinct save and does not copy modifications/stock; full Java
  Data Pack and generator configuration copying is not yet implemented.
- [Escape handling](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/title.rs#L4729-L4774):
  Title Escape leaves Title, not Quit Game. Existing Create cancels back to Solo;
  first-world Create cancels back to Title. Ctrl+Tab, Ctrl+Shift+Tab and
  Ctrl+1/2/3 operate on the real creation tab, not visible test controls.

## Explicit gaps

This work begins at the already-rendered Title screen on a clean profile.
The 1.19.4 release notes also document first-start accessibility onboarding;
Atomic intentionally does not introduce a new first-start popup in this batch.
Microsoft service opt-in, demo mode, reports, full Java world recovery/upgrades,
all actual Java world-mode/configuration values, full original screen widgets,
exact screen-size-dependent geometry, and Java client screenshot parity remain
unverified or unsupported. Existing legacy/managed save safety and ordinary
native menu operation remain required. The independent donor's behavior and
historical release notes support a contract, but never substitute for running
the original Java build; no such runtime comparison has been performed.

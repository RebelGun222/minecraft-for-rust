# Ordinary 26.4-final pause/settings and inventory control audit

Baseline: `4324296effe8139262aef9971523825e65260ae5`.
The adjacent TSV records the old visible IDs/order/labels/enabled status with
the final visible contract; old ordinal IDs replaced by semantic IDs have
separate remove and keep rows. All cases are named-world ordinary menu
contexts, not the historical standalone/practice two-button dialog.

## Evidence and limits

- [26.4 final](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4),
  [26.3 final](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3),
  [26.2 final](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-2):
  official release changes establish that Online is always in Options,
  World Options belongs in the former Open to LAN position and has the
  General and Multiplayer sections, Friends was added, and Other Players
  is only available in multiplayer-open worlds (LAN/servers/Realms).
  26.4 moves visibility into the Friends overlay, changes the Friends icon
  and reorders the pause icon buttons to match the main menu.
- A legal, pinned Rust **secondary composition witness**, not Java runtime
  proof: Horizon `fdbb47cf967baeb810516332a19c79716f27cc39` (26.4).
  Three exact registry-tree blobs were read from their pinned source URLs
  and independently hashed to the known Git tree.

  | Source file | Git blob | SHA-256 |
  |---|---|---|
  | client-render options_ui/layout.rs | 87a7abf88027ed14c8833f75f965b2084906f4f3 | 51664e45b404e6114fddc989339730f27c3913e068fd5170dbd8362226953475 |
  | client-render options_ui.rs | 2e698428f608d1115c372bdbf52089483dc2845c | a81960a10df6fc5338520778e2cbc81ee77d2c587f0e7ec53d896b2236704f38 |
  | client game interface/screens.rs | 33ad25eba0ef28612362e5c771dc31a2ab89c9fa | 4f99f6f51756cc6a566dac32a5f7095dc02328bc2c78a034fe0c9618ef9cc7c1 |

  No Horizon code/art, Mojang JAR, protected sprite or entire language
  dictionary is imported. The short verified RU labels supplied from the
  separately checked [26.4 final RU object](https://resources.download.minecraft.net/6d/6daa46d0e8f5cbaa19d34002cb291ffc48a2a220)
  are used where the exact key was verified; other text is independently
  translated rather than an assertion of exact localization parity.
  Donor-only confidence is retained as such.

## Visible outcome and deliberate gaps

- Pause: Resume, Advancements, Statistics, compact Friends icon, Options,
  World Options and Save and Quit. Unsupported Friends/Advancements/
  Statistics remain original disabled categories. The exact frozen donor's
  [pause composition](https://github.com/horizon-rust/horizon/blob/fdbb47cf967baeb810516332a19c79716f27cc39/crates/horizon-client/src/game/interface/screens.rs#L151-L288)
  is a horizontal row of four square icons after Statistics and before
  Options: Friends, Other Players, Report Bugs, Feedback. The donor's
  Friends availability follows the friends setting, Other Players the
  multiplayer context; disabled icons are excluded from keyboard focus.
  Following the Windows screenshot audit of the previous oversized text
  button, Atomic uses its existing original Title Friends glyph (30x30
  in Atomic layout units) centered in the reduced strip. No permanent
  name/detail is painted. Its disabled local icon explains unavailability
  on hover through a real anchored RU/EN tooltip; the primary label is
  independently rendered from the smaller unavailable note. The shared
  icon renderer also handles keyboard focus on enabled icons. Its
  observation-only receipt is emitted after present, names only the
  actually drawn tooltip on its corresponding icon row, and includes the
  actual returned draw rectangle; pointer-away removes these fields. The explanatory disabled
  Friends tooltip is an Atomic accessibility choice, not a claim of exact
  Java or Horizon tooltip parity. The disabled local Other Players icon
  visible in the donor is **intentionally not shown** by Atomic in its
  closed local world; official notes establish availability only, not
  Java visibility. The donor compact bug/feedback
  links are also **omitted**, not fake Mojang report actions. LAN, dedicated,
  Realms, server links, custom server dialogs and account/friends features
  are explicitly omitted or disabled, not silently represented as working.
- World Options is an actual reachable screen with General/Multiplayer
  sections in one list. Each documented original setting is disabled
  because the corresponding live world edit is not implemented. No invented
  Multiplayer submenu or fabricated rule editor. Done returns to pause.
- Options preserves the three real persistent controls: FOV is now at
  `settings.fov` (not Video), GUI scale remains `graphics.scale`, and
  camera bobbing remains `accessibility.view_bobbing`. Existing behavioral
  cycles remain; they are **not claimed to be the original FOV slider or
  full Java GUI scale units**. Online is reachable from both Origins;
  the original network/account settings are disabled. Accessibility's
  Controls link is actual navigation. Language has only the two installed
  languages and original Font Settings entry (unimplemented), no Other
  Languages dummy or direct duplicate Unicode button. Resource Packs opens
  the real existing folder panel in both menu origins; while paused,
  status says changes apply next normal world open. No live pack-reload claim.
- The reduced original Video/Accessibility/Controls subsets still have
  omissions enumerated in the TSV. Missing categories/settings which are
  shown are original documented categories, explicitly disabled: no
  invented controls or implemented-status bluff.
- Key Binds: all 18 real editable controls stay visible/reachable as a
  scrolling list, 10 visible real rows, wheel over the list (two items
  per step) or keyboard PageUp/PageDown; offsets 0/2/4/6/8. Old invented
  Previous/Next buttons are removed, Reset All enabled only when actual
  assignments differ. Exact Java categories, per-key reset buttons, search,
  UI for unsupported keybindings and the continuous original list remain
  incomplete. The reference 64 bindings are unchanged, not faked.
- Ordinary Survival, Workbench and Furnace have only actual interactive
  inventory slots; armor hint/model preview/arrow are non-clickable. Slot
  families in TSV are **logical hit identities, not native menu receipt
  IDs**. Recipe Book (official 26.4 tooltip) and offhand are missing, so
  no fake controls added. Creative's authored previous/next header arrows
  and their hit regions were removed; all 99 currently admitted real cube
  selections remain accessible with wheel over palette or keyboard
  PageUp/PageDown. Existing slot positions and saved identities unchanged;
  the bounded groups are not Java Creative's full tabs or item coverage.

## Verification

The focused Rust row audit compares the actual row constructors to the TSV
for both title settings and live pause contexts, checks the exact assigned
IDs/labels/action gates and coordinates at three sizes and all current menu
scale settings; the binding test checks every offset and union of all 18
live actions. Creative tests assert former header areas are inert and
exercise all 99 actual existing choices plus modal/input geometry. The
separate native contract validator parsed the full table without injecting
proofs. Actual native test receipts, Windows/Linux playability, and exact Java
UI are not claimed on the basis of these local tests.


The targeted native tooltip helper `.github/atomic-menu-hover264.py` consumes
only that actual post-present observation and physical focused-client pointer
movement / ordinary Tab. It preserves raw hover/focus/away PNGs, receipt
offsets, pointer receipts, and rejected attempts. The seven screenshot gates
check client consistency, the visible square icon and bounded disjoint popup,
dark panel fill, primary glyphs, separate disabled note glyphs when applicable,
visible outline, and disappearance of the popup pixels. Native text evidence
is the actual rendered receipt; pixel masks are not OCR. Disabled Friends
must be excluded from a complete physical Tab cycle; enabled Title icons
must display their corresponding actual tooltip on keyboard focus and clear
when focus leaves. The synthetic Python fixtures only exercise rejection
logic; they are not native observations.

# Ordinary in-game menu audit — Java 26.4 final
Atomic's implementation is independent; official notes confirm feature
placement and terminology, not pixel similarity or complete Java UI parity.

- [26.4 official release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-4), UI and Debug Overlay: the reorganized pause social icons include Other Players only in a world open to multiplayer; keyboard navigation and item tooltip/recipe-book accessibility were extended; F3 is the debug overlay. The new Main Menu panorama is a separate feature (no Mojang visual assets imported).
- [26.3 official release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3), World Options: accessible from pause in the former Open-to-LAN location, with General and Multiplayer settings. Not a substitute for the normal client Options menu.
- [26.2 official release notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-2), Friends List: accessible from title and pause.
- Official [26.3 snapshot 7](https://www.minecraft.net/en-us/article/minecraft-26-3-snapshot-7) notes an issue in the Advancements screen when opened from pause; official [1.21.6 notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-6) mention the Statistics button on the menu. These confirm entries, not exact coordinates in 26.4 final.

## Actual state at baseline eba6076
Pause was launched via ClientView callback to launcher/client_menu.rs, reused
model::options_page(Page::Pause), lacked direct Options, included Quit Without
Saving and undocumented Q/Enter shortcuts. World Options navigation existed
but many actions were no-ops. Named Creative initially released the cursor;
Escape had to be hit twice. Old nonseed ordinary Survival displayed a
persistent mining tutorial, target data, text durability/seed; seeded HUD
showed technical tick, pickup, placement and smelting notices. Furnace UI
showed numerical tick counts/global XP. Maps used a prototype/survival-trial
titlebar for direct modes. Technical practice modes belong to explicit
diagnostics, not the ordinary player menu.

## Scope of changes
Independent pause module presents only three enabled ordinary actions:
resume, actual Options, save+return. Unimplemented Friends / World Options /
Advancements / Statistics are clearly disabled, no fake screen/actions;
Other Players absent in offline solo. Keyboard navigation uses the existing
real renderer and hit rectangles. Esc at root resumes; Esc in Options backs
to pause. A single actual game framebuffer is preserved at the pause transition
and darkened for paused pages; normal game ticks and movement do not advance there.
Language and camera FOV apply to the active world when returning from pause;
the scale setting controls menu size and does not claim to rescale the HUD.
Key binds use the existing live editor. A missing or damaged options file
leaves the current view intact. The game title screen reloads the same saved
preferences on return. Atomic's current options UI is not full
Java 26.4 settings, narrator or recipe-book parity.

Ordinary named Creative captures directly and Esc opens pause once;
standalone legacy cursor handling remains. F3 toggles actual measured
frame rate/frame duration/position/target/seed, off by default; visible
ordinary HUD excludes tool/tick/debug tutorials and service notices,
except actionable save failures or old-save unavailable respawn. Explicit
practice screens stay separate. Inventory/furnace captions are localized
using existing glyph font, actual cooking/burn clocks rendered graphically
rather than raw tick strings. Death controls retain exact lifecycle/timing/
geometry; only captions clean and read-only actual rendered JSON receipts.
Window titles normal client now Atomic Client. Launcher still truthfully
labels the build Preview; no launcher mode selection added.

Native E2E must exercise first Esc, Options/back, Resume and Save/return on
both OS using actual drawn controls. The opt-in Atomic menu frame receipt is
solely a description of the rendered UI; no test-only action or injected world.
Local Rust tests cover menu row geometry/action disabled-state and HUD
notice filtering. There is no paired Java 26.4 runtime reference.

## Reviewed native menu evidence (not a stable release)
Exact commit `f084758ceb17eb91c5963138a76dceb2e236da9a`:
[Windows and Ubuntu menu-only native run 51993340566](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/51993340566).
Both launch the packaged application, press Play, and navigate the drawn client
controls using physical desktop keyboard and mouse input. Each `menu-outcomes.json`
reports 36 named captures. Both actually performed:

* Singleplayer → Create New World (signed seed 2) → play → Pause → Options.
* Language RU→EN→RU→EN; menu scale 100→115→85→100; E→I→E remap, with the
  inventory actually opened and closed in the world using the selected key.
* Resume and inspect actual world frames at FOV 80 and 70 with the selected
  RU and EN language; Save and Quit, then select and reopen the same world.
* Rename selected world; Re-create/Cancel, then create a different named save
  with the same seed/mode; Delete/Cancel, then delete only the selected copy's
  list entry. The original source `world.json` bytes remained unchanged.

The ordinary native menu is confirmed on these two hosted desktops. This
is not proof of Java save compatibility, graphics-driver parity on the user's
PC, networking, unsupported menu entries, or every survival mechanism.
The full gameplay acceptance gate and its independent per-route receipts are
tracked separately from menu navigation; a passing menu job never approves a
playtest binary by itself.

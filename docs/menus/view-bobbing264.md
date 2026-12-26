# View Bobbing in ordinary Atomic

**Reference, not recreated assets.** Mojang's official [1.21.11 release notes,
Graphics Presets](https://feedback.minecraft.net/hc/en-us/articles/41809981427213-Minecraft-Java-Edition-1-21-11-Mounts-of-Mayhem)
say that View Bobbing was removed from Video Settings because it duplicated
Accessibility. The official [Java 26.4 final notes, Video Settings /
Accessibility](https://feedback.minecraft.net/hc/en-us/articles/51002078163085-Minecraft-Java-Edition-26-4)
do not announce a move back or a Bobbing hotkey. In the already pinned local
`atomic-client/data/controls-java-26.4.json` all 64 default entries were checked:
neither a default F7 nor a Bobbing action is present. The table's recorded
upstream comparison is Horizon exact final commit
`fdbb47cf967baeb810516332a19c79716f27cc39`, not a Java execution measurement.

The ordinary UI therefore owns one preference in **Options → Accessibility →
View Bobbing** (also available from the Title accessibility icon). There is no
duplicate Video Settings toggle. Russian: Настройки → Доступность →
Покачивание камеры. It defaults to enabled, as the earlier Atomic renderer
did. The switch changes the existing first-person view/held-item walking
tilt; attack swing, gait, physical movement, reach, collision, loot and
storage are unchanged. This is **not** a new claim of measured Java bobbing
amplitude or third-person pose parity.

On first launch a valid V1 preferences file keeps its exact bytes and reads
bobbing as true. A deliberate settings edit writes V2 with boolean
`viewBobbing`, keeping language, FOV and menu scale. Invalid booleans, missing
or unknown V2 fields, future versions, corrupt files and non-regular paths are
rejected and cannot overwrite the original. The separate world format does
not change. Normal Survival and Creative receive the same persisted option
on entering and continuing from pause. Normal F7 is not reserved or checked
as a Bobbing shortcut. An explicitly invoked legacy training/standalone
fixture retains its previous session-only shortcut unless F7 already belongs
to a user-mapped action.

The actual presented-view receipt (opt-in native CI only) includes
`view_bobbing=true|false` taken from the Motion object used for that frame.
The independent `--menu` native route toggles the real Accessibility control
in Survival alongside live language/FOV, verifies normal F7 produces no
toggle, then restores the option; a second small isolated Creative route
uses the same visible switch and saves/reopens normally. It can also run
independently as:

    python -B .github/atomic-seeded-window.py path/to/Atomic evidence/bobbing --bobbing-creative

No native screenshots or OS pass are manufactured by the Rust unit tests.

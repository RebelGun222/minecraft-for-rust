# Atomic 0.8.9: the client, not the launcher, owns game navigation

The exact 808 public base bfeffbd launches `--atomic-menu` before a world. Keep that
boundary, the launcher's styling/files, and existing world save paths. Use a
native component on the existing Macroquad renderer, not a browser or another
UI toolkit. A single UI/navigation model produces the same rectangles for
painting, hit-testing, keyboard movement, and GUI tests. Statically drawn
Atomic art and our already bundled OFL fonts replace the approved concept's
visuals, never Mojang art. Save UI preferences separately and never migrate a
world as a side effect of selecting language or changing FOV.

| Area | Java 26.3 reference / certainty | Atomic |
|---|---|---|
| Title | Official [26.3 notes](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-3) name the new Dappled Forest panorama. [26.2](https://www.minecraft.net/en-us/article/minecraft-java-edition-26-2) added a Friends entry at title/pause. Exact installed Russian screen/positions not observed on this runner. | Approved centered Solo, Multiplayer, Realms with Language, Options, Quit, Accessibility underneath; separate labelled Friends/Realms availability. Own still violet-graphite backdrop, metal Atomic lettering and edge motif. |
| Options | 26.3 explicitly puts Online in Options; [official video guide](https://help.minecraft.net/hc/en-us/articles/36136728320013-Optimizing-Minecraft-Java-Edition-Video-Settings-and-Performance) and [1.21.11 release](https://www.minecraft.net/en-us/article/minecraft-java-edition-1-21-11) support the continuing categories Display, Quality and Performance, Preferences. Exact ordering and every individual 26.3 option are not measured. | Options grid with subordinate leaves; working FOV applied to both cameras, menu scale, RU/EN; nonworking individual rows labelled. The local rule package is an Atomic-specific addition. |
| Worlds | 26.3 notes place World Options in Pause with General/Multiplayer sections, replacing Open to LAN there. | Solo gives existing Creative and Survival paths, named Atomic worlds isolated from them, and a separate practice link. Create only accepts parameters honored by the actual game. World Options/Multiplayer visibly label unavailable server options. Atomic-only world storage. |
| Accessibility | [Official accessibility page](https://www.minecraft.net/en-us/accessibility) describes keyboard navigation, narration and graphics/audio aids. | Real focus, keyboard and pointer; no narrator/online/audio emulation. No background animations, so no reduced-motion gap. |

Comparison uses a documented reference and user concept, not a parity claim.
Unknown native UI details, game-wide localization, new generation, seed behavior,
bedrock, Java saves, login, telemetry/backends, LAN, external branded art/assets
and gameplay-stage changes are outside this release.

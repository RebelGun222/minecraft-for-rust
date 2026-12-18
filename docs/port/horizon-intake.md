# Horizon archive intake

The attached sets were inspected read-only: 18 relevant top-level ZIPs and two ZIPs inside them. One nested ZIP duplicates a separate upload. No hooks, installer/account code or archive scripts were executed, installed or moved into this project. The upstream snapshot in the archives targets 26.3; this project targets 26.4.1. Moves are gated independently on exact behavior, integration boundaries and source provenance.

| Area | Finding | Import decision |
|---|---|---|
| Aquifer | Later archive and GitHub source hashes agree. Both current Horizon and the historical MIT implementation passed all 56 original 26.4.1 block columns with Rust density. | Import only the verified MIT aquifer core and its notice; no upstream launcher or registry. |
| Structure selection | The long-set helper from the MIT snapshot matches 1,182 real Java fastutil cases, including rehash, zero and duplicates through a port-side wrapper. Weighted selectors need a new test because underlying weighted-random behavior changed. | Import tested reference order; verify weighted selection separately. |
| Terrain primitives | Historical MIT Simplex source matches 7,168 scalar 2D/3D values on both Java versions. The End Island feature is a separate, changed class. | Import the shared Simplex primitive only. |
| Terrain features | Block pile is imported after 2,100 exact trace comparisons across both Java versions. Block column is also imported after 3,528 matching traces including both tip policies. Disk and root-system remain separate candidates; disk_grass changed, and a matching configuration alone is not proof of matching placement. | Require independent placement/registry adapters and tests. |
| Biome climate | 7,590 first ordered Overworld range rows coincide; 26.4.1 has 7,595 vs 7,594 total. Humidity intervals and Ice Caves differ. | Import the independently validated temperature cache/modifier only; do not copy the 26.3 climate table. |
| Testing and infrastructure | The MIT WorldgenRandom subset matches 5,904 original cases across versions. Old carving API, workspace-specific Python wrappers and CI scripts are not drop-in. A provided server script writes EULA acceptance. | Use verified test scenarios, not automatic server, auth, hooks or launcher. |
| Resources | Horizon theme has separately licensed optional fonts/icons, not Minecraft assets. | No official JAR, protected resources or compulsory Minecraft install in the new generation adapter. |

The tests use installed originals as development oracles, not distributable inputs. This ledger does not assert that every similar class or source file is playable or interchangeable.

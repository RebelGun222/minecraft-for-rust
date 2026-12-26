# Lunar Obsidian: reproducible original HUD

Use the two supplied Atomic source archives only:
`python assemble.py <Atomic-HUD-V2-Source.zip> <Atomic-HUD-B3-Source.zip> [review.zip]`.
It validates archive hashes, reads the original B variant PNGs and creates a 512×256 nearest-filtered atlas and per-sprite RGBA provenance. No code from the archives is executed. Six B2 square-frame assets + 61 B3 details = 67. No slot contents, player, game resources or music in this atlas.

Ordinary seeded survival/creative use the original B2 frames on all nine live slots and the B3 reticle in first person; survival binds saved stack counts, wear and experience. The large training notice remains in legacy lessons, not new exploration worlds. Small ordinary messages represent actual events. Armor, air, hunger, health and offhand tiles exist as art and **are not rendered as invented data**. They need the corresponding simulations and migration. Item textures are unchanged. This is not evidence of Java runtime parity or visual approval.

HUD acceptance: check every source tile's exact RGBA hash, wear/XP boundaries and the native physical window in both OSes. At a 1000×680 window compare the opaque B2 selection and B3 crosshair, XP track and the B3 numeral on four naturally crafted planks after an ordinary save/reopen. `.github/atomic-hud-pixels.py` measures native PNGs; a flat screenshot, log or pasted mockup cannot pass the whole pipeline. No binary is uploaded by this workflow.

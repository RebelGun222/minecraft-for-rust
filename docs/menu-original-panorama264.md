# The Atomic title landscape
One gently moving locally embedded original background. No game data, Minecraft assets,
user-supplied packs, user profiles, network, 3D world initialization or test-room saves are
read at title. The labels/buttons render independently and stay sharp.

Production landscape, source commit ca520d5391cabe7016364b4cc61ac7a478567dfc. In
[CI 51990941389](https://github.com/RebelGun222/minecraft-for-rust/actions/runs/51990941389)
the ordinary Rust renderer, donor terrain, and already admitted Atomic materials rendered
12 native 640×640 views of 3 seeds. No hands, character, HUD, external screenshots,
or Minecraft textures. Seed **2792** was selected: clear hill in silhouette, near middle-
distance trees, sand and water; the other two views had an excessively close tree at
this particular camera. Eye (0.5, 21.619999, 5.5). Four horizontal 90° cameras
are cylindrically projected by `tools/title-landscape264/project.py`.
The selected raw full cylinder is SHA256 c6eefa5e5707dcce0892045c3aff9534a319b64a5c675dd5bfb7af869b3fe4fe.
`tools/title-landscape264/bake.py` applies 2px horizontally wrapped optical defocus to
the original cylinder; the title PNG is SHA256 29dcf1a4dd3535d830e3c37f6b38db716a78353ad3bf5bcc66d7b9e29638a0de,
2560×512, 700673 bytes. Foliage/water are supplied by the existing rendering stack,
not an imported official title panorama. This is visual presentation, not a world parity claim.

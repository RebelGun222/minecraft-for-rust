# Atomic native terrain backend
Source: https://github.com/jtbirdsell/voxelcraft/tree/4ac206015d13bf7475ecbd3648a648ca767d7bae (MIT; see LICENSE-DONOR-MIT). Only src/world/{worldgen,chunk,block}.rs is included. Omit entity spawn and item drops APIs through the same five cfg edits as tools/worldgen-probe264/run.py. No upstream renderer, assets, music, binaries or installation are required.

Native runs generate actual block ID + state bytes; raw IDs are not Java IDs. 2 seeds × 3 predeclared chunks = 196,608 cells, compared against all six pre-integration SHA256 fixtures, including negative X. Seed words, bounds and byte order are explicit; unknown IDs must not be silently interpreted as Java blocks.

Run: cargo test --release --locked --manifest-path third_party/atomic-voxelgen/Cargo.toml. These checks validate donor parcels only. They do not exercise Create/Play, save compatibility, Java worldgen or GUI.

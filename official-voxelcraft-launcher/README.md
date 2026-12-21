# Atomic + official VoxelCraft 1.11.0 for Windows x64

This separate Atomic preview is a launcher, not Minecraft and not a
redistribution or modification of the VoxelCraft engine.

1. Open Atomic and click «Скачать VoxelCraft 1.11.0». Atomic downloads the
   original VoxelCraft Setup and a pinned extraction tool directly from their
   release publishers. Both are checked by exact size and SHA-256. Atomic
   **never runs Setup**, requests administrator rights, or installs system-wide.
2. When «VoxelCraft скачан и проверен» appears, click «Играть». Atomic
   starts the unchanged game and uses its documented per-session options.
   Once downloaded, the game files can be verified and launched offline.
3. «Открыть папку игры» opens %LOCALAPPDATA%/Atomic/VoxelCraft-1.11.0/game.
   The game creates saves, options and logs here. Downloaded app files are in
   the sibling runtime folder. A failed transfer does not replace a runtime.
   Repair, if needed, keeps the old runtime folder as a local backup.
4. You can still point «Указать voxelcraft.exe» at a legitimate existing
   copy of the exact official 1.11.0 or use its default installed path.
   «Проверить обновления» reads the existing Atomic GitHub Releases. This
   separate preview does not replace itself with the stable Atomic release.

The launcher extracts only the stock game, INSTALL.txt, and four license
notices. The original INSTALL.txt describes upstream distribution methods,
not Atomic's download procedure. Atomic does not download the optional
independent command-line client voxelcraft-agent.exe. Settings, worlds,
saved custom paths and the older stable launcher are not migrated or replaced.

## Upstream and checks

- [VoxelCraft 1.11](https://github.com/BrendanH18/VoxelCraft/releases/tag/1.11)
  (MIT OR Apache-2.0), tagged source 0b4b511e78b9f5e76dc981ba93c5766db93e5f6d.
  The original 14,681,038-byte Setup SHA-256 is
  f30c166b02eabf4ace1747db9d6b404304c2f283439e6817794fd25b9a5da093.
  Exact extracted 36,383,232-byte executable SHA-256 is
  97301a5d7f4ca98a185ddc2771cbe59d4887f5df7e23c9897b49a9e98b72bf2c.
- [innoextract v1.13.0](https://github.com/crazy-max/innoextract/releases/tag/v1.13.0),
  Daniel Scharrer and CrazyMax fork, pinned source
  [21e1fd9 and zlib notice](https://github.com/crazy-max/innoextract/blob/21e1fd97083baf2c1ce41afb547ae6d273f4fcfb/LICENSE).
  The 5,427,464-byte Windows x64 executable SHA-256 is
  5700fb1e82e6812bb341b964470537161e07a127d29eecfe176f5198cf215a59.
  The extractor and installer container are temporary and not part of the
  launcher artifact.

## Diagnose a game that closes at launch

Click «Журнал запуска» after the game exits. This opens a local diagnostic
summary saved as atomic-last-launch.log in the game data folder. It contains
the child exit code and recognized startup facts from separate stdout and
stderr, not command lines, environment, paths, or arbitrary game text.
Nothing is uploaded. The game also writes its own more detailed voxelcraft.log.
For an unclassified crash, open «Открыть папку игры», review voxelcraft.log,
and share only the GPU line and the first error plus the next ten lines.
Remove your local profile path or player names before sharing. Atomic never
writes or deletes either upstream log; VoxelCraft rotates its own previous log.

The stock Windows VoxelCraft 1.11.0 executable only includes the DX12 backend;
this Atomic preview does not attempt unsupported renderer overrides or patch
the game. The generic Windows exit code alone is not a diagnosis. FXC X3500
is shown only if that specific compiler error was seen in this launch.

No game binary, Setup container, extractor binary, textures, game data
or user worlds are included in Atomic.exe or our source tree.

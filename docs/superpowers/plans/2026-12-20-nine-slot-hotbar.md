# Nine-slot hotbar

- [ ] Use 0.8.4 as the baseline. Compare against Java's public controls article and 26.3 release notes; no source code or game art reused.
- [ ] Test nine centered square slots for small, regular and large windows; hit testing uses the visible rectangles.
- [ ] Test 1–9, wheel in both directions across empty slots, controlled vs free pointer, and no placement from an empty slot.
- [ ] Draw a compact beveled bar and high-contrast frame over the selected slot. Use existing Atomic textures on small three-face cubes.
- [ ] Move manual check from Downloads to Home; keep startup and in-game update behavior, block duplicates, and test the Home click when current or offline.
- [ ] Re-run movement, targeting, placement/break, saves, assets, launcher and updater tests.
- [ ] On Windows, launch through Play and verify click, empty slots, wheel, numeric keys, resize, placement/break and F5 on a scratch world. Publish only after success, then verify real 0.8.4 to 0.8.5 update.

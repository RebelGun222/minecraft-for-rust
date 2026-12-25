# Creative masonry batch — 26.4
The existing 33 concrete/terracotta and 32 wood/brick/wool keys keep their
separate pages and save formats. The third page adds 34 reviewed stone and
brick identities (99 shared entries total), not 99 separate world models.
The admission table is a factual projection of the independently generated
cube-admission report (SHA-256
`47893157cb0af34612830451aa411b31d91299188494d8bce81e26969f3e32ae`).
It adds original Russian labels and original swatch palette values, not art.
Its registry version, source revisions, block/state/item IDs, full outline
and collision (two static tables), full occlusion and empty interaction
(one static table), stack and hardness are checked when the catalog loads.
The ordinary dry wooden-pickaxe comparator and admitted self-one loot
table must agree: eligible = one matching item, ineligible = no drop,
unknown = unsupported. This is **data evidence**, not implementation of
the new blocks in Survival. The screening excluded known stateful,
position-dependent, falling, interactive, transformation-tag and other
unreviewed candidates. Omitted source flags are not independently proven
false. No dynamic lighting parity or Minecraft texture parity is claimed.
The third page has distinct generated 16×16 placeholder swatches; unreviewed
local-pack or own-file art for these IDs is intentionally not decoded or
applied. Previous approved resource paths and precedence remain unchanged.
There are 0/34 verified matching Java textures. Creative placement,
selection/collision, removal and save/reopen are exercised in Rust for
all 34; Windows GUI must separately prove the third-page representative.
The v8 Creative writer uses a required explicit `creative_format:
"atomic-creative-v8"` marker; this is not the independent Survival v8 format.
Before first upgrading an existing v6/v7 (or older supported Creative)
file, it saves the original bytes to `*.pre-creative-v8.json` without
overwriting a different backup. Once upgraded, removal of every masonry
cube does not downgrade v8. Unknown or foreign format/identity files are
rejected without rewriting them. Native fixture only touches the isolated
runner world and restores it afterwards.

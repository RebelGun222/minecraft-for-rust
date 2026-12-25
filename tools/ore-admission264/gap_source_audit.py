#!/usr/bin/env python3
"""Read-only source-gap comparison. Fetch option is explicit, pins only public
licensed source files, caches them OUTSIDE this repo. No code is compiled or
copied into Atomic. SHA-1 is the source Git blob identity, SHA-256 recorded.
"""
import argparse
import hashlib
import json
from pathlib import Path
import re
import urllib.request

VOX=('BrendanH18/VoxelCraft','af4618ba05e64ba59d168053767733027af32488')
PUM=('Pumpkin-MC/Pumpkin','87cc42ad5031651bcb2775b4c181e25f38b39b27')
VRI=('Minestom/VanillaReimplementation','737f3d22a79698407ac38f43c1d5d6b9c45d9a02')
SOURCES={
 'mining':(VOX,'src/mining.rs','cf75c9527f8e1017efff9effa6a1e455711d8616'),
 'block':(VOX,'src/world/block.rs','f82f069e66539d60a420e1a64c56944280fa2f6f'),
 'cave':(VOX,'src/world/cave_blocks.rs','80bfcf4a8bb486c6d4c9407ab9cae7d10f4f501a'),
 'session':(VOX,'src/session/mining.rs','edb9fee011ade8f4a87cd1fdef13d0e569d7872b'),
 'entity':(VOX,'src/entity/mod.rs','19379d8587706ebd9af40abb24d3321097f2304f'),
 'experience':(VOX,'src/simulation/experience.rs','b4a3023aca0cc16b2c0879162c0aab75f13dfb0f'),
 'redstone':(VOX,'src/world/redstone.rs','c8267aeab0c326c3eb6278864e19538bb8abf9d8'),
 'contacts':(VOX,'src/world/redstone_contacts.rs','8a63c948222867fbc91547175034330e9332b43c'),
 'random_ticks':(VOX,'src/world/random_ticks.rs','ba81e69bdfbd646bde964c2a405e1b8675cad9af'),
 'components':(VOX,'src/loot_data/function.rs','3ab73000cd78716012baf3a796a34fcd1c0c9fc8'),
 'weather':(VOX,'src/simulation/weather.rs','04eff924e02340388fe89642be08f84e28216241'),
 'geology':(VOX,'src/world/ore.rs','399a92fbb364d153fb37354514731ed41488216a'),
 'pumpkin_redstone':(PUM,'crates/pumpkin-core/src/block/blocks/redstone/redstone_ore.rs','ccb36611e5281e710f22fa0fd4f8ea89cd380d6c'),
 'vri_xp':(VRI,'loot-table/src/main/java/net/minestom/vanilla/loot/BlockExperience.java','5ba74bd09172bae3c490e1e526f64dc84499fe4b'),
 'voxel_license':(VOX,'LICENSE-MIT','ce9890c57c867cdb8df88559208d003960e19222'),
 'pumpkin_license':(PUM,'LICENSE','f288702d2fa16d3cdf0035b15a9fcbc552cd88e7'),
 'vri_license':(VRI,'LICENSE','261eeb9e9f8b2b4b0d119366dda99c6fd7d35c64'),
}


def require(ok,message):
    if not ok: raise ValueError(message)


def read_sources(cache,fetch):
    raw={}; refs={}
    for key,((repo,commit),path,blob) in SOURCES.items():
        url=f'https://raw.githubusercontent.com/{repo}/{commit}/{path}'
        file=cache/(blob+'.txt')
        if not file.exists() and fetch:
            with urllib.request.urlopen(url,timeout=25) as f: content=f.read()
            require(hashlib.sha1(f'blob {len(content)}\0'.encode()+content).hexdigest()==blob,'untrusted source bytes '+key)
            file.write_bytes(content)
        content=file.read_bytes();require(hashlib.sha1(f'blob {len(content)}\0'.encode()+content).hexdigest()==blob,'source cache wrong '+key)
        raw[key]=content.decode();refs[key]={'repo':repo,'commit':commit,'path':path,'git_blob':blob,'sha256':hashlib.sha256(content).hexdigest()}
    return raw,refs


def compare(s,refs):
    # Read actual published source branches, not another hand-maintained range table.
    fn=s['mining'].split('pub fn ore_xp(',1)[1].split('pub fn mined_xp(',1)[0]
    voxel={}
    for names,lo,hi in re.findall(r'((?:Block::[A-Z_]+(?:\s*\|\s*)?)+)\s*=>\s*\((\d+),\s*(\d+)\)',fn):
        for name in re.findall(r'Block::([A-Z_]+)',names):voxel[name]=[int(lo),int(hi)]
    # Explicit base mapping of all normal/deepslate variants. Lit variants use
    # donor-private IDs, never re-use these numbers as Java block states.
    base=s['block'].split('pub fn as_stone_ore(',1)[1].split('pub fn is_deepslate_ore',1)[0]
    for deep,normal in re.findall(r'Block::(DEEPSLATE_[A-Z_]+)\s*=>\s*Block::([A-Z_]+)',base):
        if normal in voxel:voxel[deep]=voxel[normal]
    # Resolve the donor's shortened QUARTZ_ORE identifier through its own explicit
    # registry name, not a string guess or the unrelated Java numeric ID.
    q=re.search(r'pub const QUARTZ_ORE: Block = Block\((\d+)\);',s['block'])
    require(q is not None and re.search(r'\b'+q[1]+r' => \("nether quartz ore",',s['block']) is not None,'quartz alias missing')
    voxel['NETHER_QUARTZ_ORE']=voxel.pop('QUARTZ_ORE')
    vri={k:[int(a),int(b)] for k,a,b in re.findall(r'entry\(Block\.([A-Z_]+), new Amount\.Uniform\((\d+), (\d+)\)\)',s['vri_xp'])}
    common=sorted(set(voxel)&set(vri));require(len(common)==11 and all(voxel[k]==vri[k] for k in common),'XP common range disagreement')
    require('NETHER_GOLD_ORE' in vri and 'NETHER_GOLD_ORE' not in voxel,'expected omitted direct range changed')
    require('rng.next_f32()' in fn and 'random.nextInt(min, max + 1)' in s['vri_xp'],'XP RNG method drift')
    require('touch_redstone_ore(pos)' in s['session'] and 'drop_mined_xp(block, pos, tool)' in s['session'],'missing actual mining hooks')
    require(all(t in s['redstone'] for t in ('fn extinguish_ore','fn touch_redstone_ore','random_tick(AT)','glowing.emission(), 9')),'redstone toggle/random tick evidence drift')
    require('touch_redstone_ore(p)' in s['contacts'],'missing contact hook')
    require(all(t in s['pumpkin_redstone'] for t in ('fn attack','fn use_with_item','fn on_entity_step','fn random_tick','is_stepping_carefully','placement_target')),'reference missing complete event surface')
    require(all(t in s['components'] for t in ('Kind::CopyComponents','Source::BlockEntity','Source::Tool','Source::Entity','fn copy_components')),'copy-components context drift')
    require(all(t in s['entity'] for t in ('drop_mined_xp','spawn_xp','orbs_to_string')) and 'PICKUP_INTERVAL' in s['experience'],'XP host missing')
    require('tick_random_rules' in s['random_ticks'] and 'RAIN_DELAY' in s['weather'],'ambient scheduling evidence drift')
    require('per-cell hash' in s['geology'] and 'not Java' in s['geology'],'generator limitation drift')
    require('MIT License' in s['voxel_license'] and 'GNU GENERAL PUBLIC LICENSE' in s['pumpkin_license'] and 'Apache License' in s['vri_license'],'license drift')
    return {'sources':refs,'licensed_candidates':{'VoxelCraft':'MIT (selected); source comparison only','Pumpkin':'GPL-3.0; reference only, no source port here','VanillaReimplementation':'Apache-2.0; reference only'},'xp_common_ranges':{k:vri[k] for k in common},'xp_reference_without_explicit_voxel_range':{k:vri[k] for k in sorted(set(vri)-set(voxel))},'xp_observations':{'voxel_draw':'float scaling','vri_draw':'inclusive integer','java_26_4':'no live paired observation; not established'},'redstone':{'voxel':'attack/contact hooks, state edit, extinguish on random tick, emission test; donor fixture is 26.3','pumpkin':'attack/use/step/random tick; careful step and placement pass/consume reference','atomic':'both state ranges compile V2 but no event/light/state host'},'components':{'voxel':'typed owner sources + include/exclude component copying, custom storage representation','atomic':'restricted named-component-absent proof; no arbitrary populated owner host'},'ambient':{'voxel':'random tick index, independent weather timers, ore source self-declares non-Java seed parity','atomic':'no general ambient tick/light/weather/mob event host established by #18 ore replay'},'status':'source comparison only; no donor execution or game mechanic admission'}


def main():
    p=argparse.ArgumentParser(description=__doc__);p.add_argument('--cache',type=Path,required=True);p.add_argument('--fetch',action='store_true');p.add_argument('--write',action='store_true');a=p.parse_args()
    if a.fetch:a.cache.mkdir(parents=True,exist_ok=True)
    observed=compare(*read_sources(a.cache,a.fetch));out=Path(__file__).with_name('gap-sources-v16.json'); text=json.dumps(observed,sort_keys=True,indent=2)+'\n'
    if a.write:out.write_text(text)
    else:require(out.read_bytes()==text.encode(),'source comparison drift')
    print('source gap evidence verified:',len(observed['sources']),'pinned files')

if __name__=='__main__':main()

"""Project only ordinary Survival's verified plain-grid recipes and slab self-drop.

Input files are the independent, local Atomic factual projections for exact Java
26.3. This command never downloads or republishes game files.
"""

import argparse
import hashlib
import json
from pathlib import Path
import sys

RULES_SHA = 'dfda9f5a5b58e6e8963b60f2dfa0f5da59020ec48122772130ecb2e618c40ff4'
ITEMS_SHA = 'b41ed925facefb1ec170fa01dac98840c5b6623a96dcaad0ef069ded333b8eb1'
SLAB = 'minecraft:cobblestone_slab'
ROCK = 'minecraft:cobblestone'
LOG = 'minecraft:oak_log'
BOARDS = 'minecraft:oak_planks'
STICK = 'minecraft:stick'
TABLE = 'minecraft:crafting_table'
WOOD_PICK = 'minecraft:wooden_pickaxe'
STONE_PICK = 'minecraft:stone_pickaxe'
LOOT = 'minecraft:blocks/cobblestone_slab'
HAND = 'hand_or_workbench'
BENCH = 'workbench'
RECIPE_IDS = (BOARDS, STICK, TABLE, WOOD_PICK, SLAB, STONE_PICK)
TAGS = {'minecraft:oak_logs': LOG, 'minecraft:planks': BOARDS, 'minecraft:wooden_tool_materials': BOARDS}


def require(value, explanation):
    if not value:
        raise ValueError(explanation)


def read_pinned(path, pin):
    with path.open('rb') as file:
        contents = file.read(24 * 1024 * 1024 + 1)
    require(len(contents) <= 24 * 1024 * 1024 and hashlib.sha256(contents).hexdigest() == pin,
            'Expect the pinned 26.3 factual projection: ' + path.name)
    return json.loads(contents)


def expand_tag(tags, name, optional_chain=()):
    require(name in tags and name not in optional_chain and len(optional_chain) < 30, 'Invalid ingredient tag')
    return set().union(*(expand_tag(tags, n[1:], (*optional_chain, name)) if n.startswith('#') else {n}
                         for n in tags[name]))


def project(source, properties):
    require(source.get('target') == '26.3' and source.get('schema') == 1, 'Wrong target')
    own = {LOG, BOARDS, STICK, TABLE, ROCK, WOOD_PICK, SLAB, STONE_PICK}
    tags = {}
    for tag, supported in TAGS.items():
        members = expand_tag(source['item_tags'], tag)
        require(supported in members, 'Supported member missing from ' + tag)
        tags[tag] = sorted(own & members)
    stone_options = expand_tag(source['item_tags'], 'minecraft:stone_tool_materials')
    require(stone_options == {ROCK, 'minecraft:blackstone', 'minecraft:cobbled_deepslate'},
            'The independently checked stone ingredient family differs')
    tags['minecraft:stone_tool_materials'] = sorted(own & stone_options)
    for k in (LOG, BOARDS, STICK, ROCK):
        data = properties[k]
        require(data.get('component_keys_present') in ([], ['minecraft:cooking_fuel']),
                k + ' has unverified owned ingredients or remainders')
        require(data.get('stack_limit') == {'status': 'agreed_reference_not_measured', 'value': 64},
                k + ' unexpectedly changed stack size')
    require(properties[SLAB].get('stack_limit') == {'status':'agreed_reference_not_measured','value':64},
            'Slab stack size not proved')
    recipes = {}
    expected_kind = {BOARDS: 'shapeless', STICK: 'shaped', TABLE:'shaped',WOOD_PICK:'shaped',SLAB:'shaped',STONE_PICK:'shaped'}
    expected_station = {BOARDS:HAND, STICK:HAND, TABLE:HAND,WOOD_PICK:BENCH,SLAB:BENCH,STONE_PICK:BENCH}
    expected_counts = {BOARDS:4,STICK:4,TABLE:1,WOOD_PICK:1,SLAB:6,STONE_PICK:1}
    for k in RECIPE_IDS:
        rule = source['recipes'][k]
        require(rule['kind'] == expected_kind[k] and rule['station'] == expected_station[k]
                and rule['result'] == {'item':k,'count':expected_counts[k]}, 'recipe output/station differs: '+k)
        if k == STONE_PICK:
            require(rule.get('remainders') == {}, 'Missing explicit checked stone pickaxe remainders')
        if rule['kind'] == 'shapeless':
            require(k == BOARDS and rule['ingredients'] == [['#minecraft:oak_logs']], 'wrong shapeless ingredients')
            recipe = {'ingredients':rule['ingredients']}
        else:
            recipe = {'shape':rule['shape'],'mirror':rule['mirror']}
            options = [opt for row in rule['shape'] for cell in row if cell for opt in cell]
            require(all(x in (STICK,ROCK) or x.startswith('#') and x[1:] in tags for x in options), 'unexpected ingredient')
        recipes[k] = dict(recipe, kind=rule['kind'], station=rule['station'], result=rule['result'], remainders={})
    require(recipes[SLAB]['shape'] == [[[ROCK],[ROCK],[ROCK]]], 'Not the exact three-slabs recipe')
    table = source['loot'][LOOT]
    source_entry = table['pools'][0]['entries'][0]
    common = {'op':'constant','value':1}
    zero = {'op':'constant','value':0}
    double_test = {'op':'match_block','blocks':[SLAB],'state':{'type':'double'}}
    double_count = {'op':'set_count','add':False,'conditions':[double_test],'count':{'op':'constant','value':2}}
    require(table['context']=='block' and not table['functions'] and len(table['pools'])==1
            and table['pools'][0]['rolls']==common and table['pools'][0]['bonus_rolls']==zero
            and not table['pools'][0]['conditions'] and not table['pools'][0]['functions']
            and table['pools'][0]['entries']==[{'kind':'item','item':SLAB,'weight':1,'quality':0,'conditions':[],
                'functions':[double_count, {'op':'explosion_decay','conditions':[]}]}]
            and source_entry['item']==SLAB, 'Slab loot does not match the ordinary drop')
    # No explosion simulation in this ordinary acquisition slice. The chosen
    # block-state condition and result amount are verified and preserved.
    output_table = {'context':'block','functions':[],'random_sequence':None,'pools':[{
        'rolls':common,'bonus_rolls':zero,'conditions':[],'functions':[],'entries':[
            {'kind':'item','item':SLAB,'weight':1,'quality':0,'conditions':[],'functions':[double_count]}]}]}
    return {'schema':1,'target':'26.3','items':sorted(own),'item_tags':tags,'enchantment_tags':{},
            'recipes':recipes,'loot':{LOOT:output_table},
            'provenance':'Independent Atomic plain ordinary Survival recipe and normal slab-drop projection; no explosion or Java timing claim'}


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument('recipes_and_loot',type=Path); cli.add_argument('item_parameters',type=Path)
    cli.add_argument('output',type=Path); cli.add_argument('--verify-game',action='store_true')
    a=cli.parse_args()
    try:
        data=project(read_pinned(a.recipes_and_loot,RULES_SHA),read_pinned(a.item_parameters,ITEMS_SHA))
        packed=(json.dumps(data,sort_keys=True,separators=(',',':'),allow_nan=False)+'\n').encode()
        if a.verify_game:
            with a.output.open('rb') as file:
                require(file.read(len(packed)+1)==packed,'Own survival packet differs')
        else:
            with a.output.open('xb') as file:
                file.write(packed)
        print(len(data['recipes']),len(data['loot']),hashlib.sha256(packed).hexdigest())
    except (OSError,ValueError,KeyError,IndexError,TypeError) as err:
        print(f'Ordinary Survival packet rejected: {err}',file=sys.stderr)
        return 2
    return 0


if __name__ == '__main__':
    sys.exit(main())

"""Pure receipt chronology checks, not simulated native input or a new native result."""
import importlib.util
import hashlib
import json
from pathlib import Path
import sys
import unittest
spec=importlib.util.spec_from_file_location('food',Path(__file__).with_name('atomic-loop-food.py'))
food=importlib.util.module_from_spec(spec);spec.loader.exec_module(food)

ANCHOR=(3,19,12);TARGET=(3,20,12)
PREFIX='Atomic ordinary placement: slot=1 item=Planks anchor=[3, 19, 12] cell=[3, 20, 12] changed='
EDGE='Atomic native pointer edge: left_pressed=false left_released=false left_down=false '
# The actual first failed Linux artifact collapsed each physical tap into
# press+release in one game frame, and accepted the second requested placement.
# These three real edge/placement pairs are the complete erroneous sequence.
OLD_EDGE=EDGE+'right_pressed=true right_released=true right_down=false bind_attack_pressed=false bind_attack_down=false bind_use_pressed=true bind_use_down=false captured=true switched=false active=true slot=1 held=false food_handled=false target=Some(([3, 19, 12], Some([3, 20, 12]))) mining=Idle'
OLD_NEXT=OLD_EDGE.replace('([3, 19, 12], Some([3, 20, 12]))','([3, 20, 12], Some([3, 21, 12]))')
OTHER='Atomic ordinary placement: slot=1 item=Planks anchor=[3, 20, 12] cell=[3, 21, 12] changed=false'
OLD_RACE='\n'.join([OLD_EDGE,PREFIX+'false',OLD_EDGE,PREFIX+'true',OLD_NEXT,OTHER])+'\n'
# Synthetic unit-predicate inputs representing the required separately
# observed physical press and release; never claimed as native evidence.
PRESS=OLD_EDGE.replace('right_pressed=true right_released=true right_down=false','right_pressed=true right_released=false right_down=true').replace('bind_use_down=false','bind_use_down=true')
RELEASE=PRESS.replace('right_pressed=true right_released=false right_down=true','right_pressed=false right_released=true right_down=false').replace('bind_use_pressed=true bind_use_down=true','bind_use_pressed=false bind_use_down=false')

def snapshot(count,selected=1,item='atomic:planks'):
    slots=[None]*36
    if count:slots[1]={'item':item,'count':count,'wear':0}
    return 'Atomic hotbar state: '+json.dumps({'mode':'survival','selected':selected,'slots':slots})+'\n'

class NativePlacementReceipt(unittest.TestCase):
    def receipt(self,text):return food.one_placement_receipt(text,1,'Planks',ANCHOR,TARGET)
    def test_in_flight_press_must_not_unlock_next_request(self):
        self.assertIsNone(self.receipt(''))
        self.assertIsNone(self.receipt(PRESS+'\n'))
        self.assertIsNone(self.receipt(PRESS+'\n'+PREFIX+'true')) # buffered partial line
        yes=self.receipt(PRESS+'\n'+PREFIX+'true\n')
        self.assertIsNotNone(yes);self.assertTrue(yes['changed']);self.assertEqual(yes['press'],PRESS)
        no=self.receipt(PRESS+'\n'+PREFIX+'false\n')
        self.assertIsNotNone(no);self.assertFalse(no['changed'])
    def test_exact_old_race_and_foreign_contact_remain_red(self):
        with self.assertRaises(AssertionError):self.receipt(OLD_RACE)
        for bad in (PRESS+'\n'+PREFIX+'true\n'+OTHER+'\n',PRESS+'\n'+PREFIX+'true\n'+PREFIX+'true\n',PRESS+'\n'+PRESS+'\n'+PREFIX+'false\n',PRESS+'\n'+OTHER+'\n',PREFIX+'true\n'):
            with self.assertRaises(AssertionError):self.receipt(bad)
    def test_release_requires_separate_game_observed_edge(self):
        self.assertIsNone(food.one_placement_release(''))
        self.assertIsNone(food.one_placement_release(RELEASE))
        self.assertEqual(food.one_placement_release(RELEASE+'\n'),RELEASE)
        with self.assertRaises(AssertionError):food.one_placement_release(PRESS+'\n')
        with self.assertRaises(AssertionError):food.one_placement_release(RELEASE+'\n'+OTHER+'\n')
    def test_count_debit_and_no_duplicate_or_foreign_item(self):
        self.assertIsNone(food.placement_count_receipt(snapshot(9),1,'atomic:planks',9,True))
        self.assertEqual(food.placement_count_receipt(snapshot(9)+snapshot(8),1,'atomic:planks',9,True),8)
        self.assertEqual(food.placement_count_receipt(snapshot(1)+snapshot(0),1,'atomic:planks',1,True),0)
        self.assertEqual(food.placement_count_receipt(snapshot(9),1,'atomic:planks',9,False),9)
        for wrong in (snapshot(7),snapshot(10),snapshot(8,item='atomic:wood'),snapshot(8,selected=0),snapshot(7)+snapshot(8),snapshot(8)+snapshot(9)):
            with self.assertRaises(AssertionError):food.placement_count_receipt(wrong,1,'atomic:planks',9,True)
        with self.assertRaises(AssertionError):food.placement_count_receipt(snapshot(8),1,'atomic:planks',9,False)

def replay_actual_old(path):
    raw=Path(path).read_bytes()
    assert hashlib.sha256(raw).hexdigest()=="0d391ca02da2cc3c526fbee6fc4afc684463643c23d21516d356a6d8faf513c5"
    native=raw.decode().splitlines()[1336:1345]
    relevant="\n".join(r for r in native if r.startswith(("Atomic native pointer edge:","Atomic ordinary placement:")))+"\n"
    assert relevant==OLD_RACE,"archived native input order differs from pinned negative fixture"
    with unittest.TestCase().assertRaises(AssertionError):
        food.one_placement_receipt(relevant,1,'Planks',ANCHOR,TARGET)
    print("Exact archived native three-request delayed-log race remains rejected.")

if __name__=='__main__':
    if len(sys.argv)==3 and sys.argv[1]=='--native-log':
        result=unittest.main(argv=[sys.argv[0]],exit=False).result
        assert result.wasSuccessful()
        replay_actual_old(sys.argv[2])
    else:unittest.main()

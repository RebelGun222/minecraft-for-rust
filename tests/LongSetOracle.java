import it.unimi.dsi.fastutil.longs.LongOpenHashSet;
import java.nio.file.*;
import java.util.*;

class LongSetOracle {
    public static void main(String[] args) throws Exception {
        var rows = new ArrayList<String>();
        long[][] edges = {
            {}, {0}, {0,0,0}, {7,0,7,-4,0,-4},
            {Long.MIN_VALUE, Long.MAX_VALUE, -1, 0, 1, Long.MIN_VALUE},
            {4294967296L, 4294967295L, -4294967296L, -4294967295L},
        };
        for (long[] values : edges) rows.add(row(values));
        int[] sizes = {0,1,2,7,10,15,16,17,22,23,24,25,26,47,48,49,50,95,96,97,128,255,256,257,511,512,1024,4096};
        for (long seed : new long[]{0,1,-1,12345,-987654321,Long.MIN_VALUE,Long.MAX_VALUE}) {
            var rng = new SplittableRandom(seed);
            for (int n : sizes) for (int mode=0; mode<6; mode++) {
                long[] values = new long[n];
                for (int i=0; i<n; i++) {
                    int x = rng.nextInt(-20000,20001), z = rng.nextInt(-20000,20001);
                    values[i] = switch(mode) {
                        case 0 -> rng.nextLong();
                        case 1 -> rng.nextInt(-32,33);
                        case 2 -> (x&0xffff_ffffL) | ((long) z<<32);
                        case 3 -> i%3==0 ? 0 : (i%2==0? -(long)i : i);
                        case 4 -> ((long)i<<32) | (i&0xffff_ffffL);
                        default -> (i==0 ? Long.MIN_VALUE : (i%7==0 ? values[i-1] : Long.MAX_VALUE-i));
                    };
                }
                rows.add(row(values));
            }
        }
        Files.write(Path.of(args[0]), rows);
    }
    private static String row(long[] values) {
        var set = new LongOpenHashSet();
        var first = new HashMap<Long,Integer>();
        var s = new StringJoiner(",");
        for (int i=0; i<values.length; i++) {
            s.add(Long.toString(values[i]));
            set.add(values[i]); first.putIfAbsent(values[i],i);
        }
        var result = new StringJoiner(",");
        var it=set.iterator();
        while(it.hasNext()) result.add(first.get(it.nextLong()).toString());
        return s+"\t"+result;
    }
}

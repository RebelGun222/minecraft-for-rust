import java.nio.file.Files;
import java.nio.file.Path;
import java.util.ArrayList;
import java.util.List;
import java.util.StringJoiner;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.WorldgenRandom;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;

/** Original fixture for deterministic game-world PRNG calls only. No level or server starts. */
class WorldgenWrapperOracle {
    private static final long[] SEEDS={
        0L,1L,-1L,12345L,-987654321L,Long.MIN_VALUE,Long.MAX_VALUE,0x1234fedc5678ab90L
    };
    private static final int[][] PLACES={
        {0,0},{16,16},{-16,-16},{32,-48},{-16,15},{-30000000,29999999},
        {Integer.MIN_VALUE,Integer.MAX_VALUE},{Integer.MAX_VALUE,Integer.MIN_VALUE},
        {14543,-54321}
    };
    private static final int[] STAGES={0,11,-1,214749,Integer.MIN_VALUE,Integer.MAX_VALUE};
    private static final int[] WIDTHS={1,5,17,26,27,31,32};
    private static final int[] BOUNDS={10,256,1073741825};

    private static WorldgenRandom[] wrap(boolean legacy,long seed,int count) {
        RandomSource delegate=legacy?new LegacyRandomSource(seed):new XoroshiroRandomSource(seed);
        var result=new WorldgenRandom[count];
        for(int i=0;i<count;i++){
            result[i]=new WorldgenRandom(delegate);
            delegate=result[i];
        }
        return result;
    }
    private static String counters(WorldgenRandom[] wrappers) {
        var out=new StringJoiner("/");
        for(var wrapper:wrappers) out.add(Integer.toString(wrapper.getCount()));
        return out.toString();
    }
    private static String bits(WorldgenRandom rng){
        var out=new StringJoiner("/");
        for(int width:WIDTHS)out.add(Integer.toString(rng.next(width)));
        return out.toString();
    }
    private static String mixed(RandomSource rng) {
        var out=new StringJoiner("/");
        for(int bound:BOUNDS)out.add(Integer.toString(rng.nextInt(bound)));
        out.add(Long.toString(rng.nextLong()));
        out.add(rng.nextBoolean()?"1":"0");
        out.add(Integer.toHexString(Float.floatToRawIntBits(rng.nextFloat())));
        out.add(Long.toHexString(Double.doubleToRawLongBits(rng.nextDouble())));
        return out.toString();
    }
    private static void sample(List<String> rows,boolean legacy,int depth,long seed,int x,int z,int i,String method, int warm) {
        var wrappers=wrap(legacy,seed,depth);
        var rng=wrappers[depth-1];
        rng.consumeCount(warm);
        String initial=counters(wrappers);
        long arg=seed^0x6789aabb0011eeffL;
        int feature=x;
        int stage=STAGES[i%STAGES.length];
        long decoration=0;
        switch(method){
            case "base" -> {}
            case "reseed" -> rng.setSeed(arg);
            case "decoration" -> decoration=rng.setDecorationSeed(arg,x,z);
            case "feature" -> rng.setFeatureSeed(arg,feature,stage);
            case "large" -> rng.setLargeFeatureSeed(arg,x,z);
            case "salted" -> rng.setLargeFeatureWithSalt(arg,x,z,stage);
            default -> throw new AssertionError(method);
        }
        String after=counters(wrappers);
        String draws=bits(rng);
        String mixed=mixed(rng);
        String finish=counters(wrappers);
        rows.add("MC_WORLDGEN_WRAP "+(legacy?"legacy":"xoroshiro")+" "+depth+" "+method+" "+seed+" "+arg+" "+
            x+" "+z+" "+feature+" "+stage+" "+warm+" "+decoration+" "+initial+" "+after+" "+draws+" "+mixed+" "+finish);
    }
    private static void forks(List<String> rows,boolean legacy,int depth,long seed,int x,int z){
        var wrappers=wrap(legacy,seed,depth);
        var rng=wrappers[depth-1];
        rng.consumeCount(3);
        String before=counters(wrappers);
        var direct=rng.fork();
        var factory=rng.forkPositional();
        String after=counters(wrappers);
        String forked=mixed(direct);
        String positional=mixed(factory.at(x,-64,z));
        String resumed=mixed(rng);
        rows.add("MC_WORLDGEN_FORK "+(legacy?"legacy":"xoroshiro")+" "+depth+" "+seed+" "+x+" "+z+" "+
            before+" "+after+" "+forked+" "+positional+" "+resumed+" "+counters(wrappers));
    }
    public static void main(String[] args)throws Exception{
        var rows=new ArrayList<String>();
        for(boolean legacy:new boolean[]{false,true})for(int depth:new int[]{1,2,3})for(long seed:SEEDS){
            for(int i=0;i<PLACES.length;i++){
                var p=PLACES[i];
                for(String op:new String[]{"base","reseed","decoration","feature","large","salted"}){
                    sample(rows,legacy,depth,seed,p[0],p[1],i,op,0);
                    sample(rows,legacy,depth,seed,p[0],p[1],i,op,7);
                }
                forks(rows,legacy,depth,seed,p[0],p[1]);
            }
        }
        for(long seed:SEEDS)for(int[] p:PLACES)for(long salt:new long[]{0L,987234911L,Long.MIN_VALUE,Long.MAX_VALUE}){
            var rng=WorldgenRandom.seedSlimeChunk(p[0],p[1],seed,salt);
            rows.add("MC_WORLDGEN_SLIME "+seed+" "+salt+" "+p[0]+" "+p[1]+" "+mixed(rng));
        }
        Files.write(Path.of(args[0]),rows);
    }
}

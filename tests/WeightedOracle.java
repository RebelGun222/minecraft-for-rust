// Java's coordinate seed, the same thread-local RNG constructor as ModelBlockRenderer,
// and the WeightedList selection used by the vanilla WeightedVariants.
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.Locale;
import java.util.Random;
import java.util.zip.ZipFile;
import com.google.gson.JsonParser;
import net.minecraft.SharedConstants;
import net.minecraft.core.BlockPos;
import net.minecraft.server.Bootstrap;
import net.minecraft.util.RandomSource;
import net.minecraft.util.random.WeightedList;
import net.minecraft.world.level.block.Blocks;

class WeightedOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var rand=RandomSource.createThreadLocalInstance(0);
        var points = new Random(0x1234ABCDL);
        try(var jar=new ZipFile(args[0])) {
            for(var block : new String[]{"stone","dirt"}) {
                var state=(block.equals("stone")?Blocks.STONE:Blocks.DIRT).defaultBlockState();
                var key="assets/minecraft/blockstates/"+block+".json";
                var entries=JsonParser.parseReader(new InputStreamReader(jar.getInputStream(jar.getEntry(key)),
                    StandardCharsets.UTF_8)).getAsJsonObject().getAsJsonObject("variants").getAsJsonArray("");
                var builder=new WeightedList.Builder<Integer>();
                for(int i=0;i<entries.size();i++) {
                    var v=entries.get(i).getAsJsonObject();
                    builder.add(i,v.has("weight")?v.get("weight").getAsInt():1);
                }
                var weighted=builder.build();
                for(int i=0;i<2048;i++) {
                    int x=i<64?i-32:points.nextInt(), y=i<64?-64+i:points.nextInt(), z=i<64?31-i:points.nextInt();
                    long seed=state.getSeed(new BlockPos(x,y,z));
                    rand.setSeed(seed);
                    System.out.printf(Locale.ROOT,"MC_VARIANT %d %d %d %d %d %d%n",
                        net.minecraft.world.level.block.Block.getId(state),x,y,z,seed,weighted.getRandomOrThrow(rand));
                }
            }
        }
        for(int i=0;i<1024;i++) {
            long seed=points.nextLong();
            int bound=switch(i%5){case 0->3;case 1->17;case 2->256;case 3->1073741825;default->2147483647;};
            rand.setSeed(seed);
            System.out.printf(Locale.ROOT,"MC_RANDOM %d %d %d%n",seed,bound,rand.nextInt(bound));
        }
    }
}

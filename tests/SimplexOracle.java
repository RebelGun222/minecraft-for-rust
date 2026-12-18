import java.nio.file.*;
import java.util.*;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.synth.SimplexNoise;

class SimplexOracle {
    public static void main(String[] args) throws Exception {
        var rows=new ArrayList<String>();
        for (String rng : List.of("legacy", "modern"))
            for (long seed : new long[]{0, 1, -1, 12345, -987654321, Long.MIN_VALUE, Long.MAX_VALUE})
                for (boolean skipped : new boolean[]{false, true}) {
                    var r = rng.equals("legacy") ? new LegacyRandomSource(seed) : new XoroshiroRandomSource(seed);
                    var simplex = new SimplexNoise(r, skipped);
                    var points = new SplittableRandom(40879331L);
                    for (int i=0; i<128; ++i) {
                        double extent = switch(i%4){case 0->1;case 1->256;case 2->32768;default->33554432;};
                        double x = points.nextDouble(-extent,extent);
                        double y = points.nextDouble(-extent,extent);
                        double z = points.nextDouble(-extent,extent);
                        rows.add(String.format(Locale.ROOT, "%s %d %d %016x %016x %016x %08x %08x",
                            rng, seed, skipped?1:0, Double.doubleToRawLongBits(x), Double.doubleToRawLongBits(y),
                            Double.doubleToRawLongBits(z), Float.floatToRawIntBits(simplex.get(x,y)),
                            Float.floatToRawIntBits(simplex.get(x,y,z))));
                    }
                }
        Files.write(Path.of(args[0]), rows);
    }
}

import java.nio.file.*;
import java.util.ArrayList;
import java.util.Locale;
import java.util.SplittableRandom;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.synth.SmearedPerlinNoise;

class SmearedPerlinOracle {
  public static void main(String[] args) throws Exception {
    var rows = new ArrayList<String>();
    for (boolean legacy : new boolean[]{true,false})
      for (long seed : new long[]{0,1,-1,12345,-987654321,Long.MIN_VALUE,Long.MAX_VALUE})
        for (double smear : new double[]{0,0.125,0.25,1,4,8,684.412}) {
          var rnd = legacy ? new LegacyRandomSource(seed) : new XoroshiroRandomSource(seed);
          var perlin = new SmearedPerlinNoise(rnd,smear);
          for (double edge : new double[]{-33554432,-1,-0.5,-0.125,0,0.125,0.5,1,33554432})
            for (double y : new double[]{Math.nextDown(edge),edge,Math.nextUp(edge)})
              rows.add(row(legacy,seed,smear,perlin,1.1875,y,-1.0625));
          var points = new SplittableRandom(5918035);
          for (int i=0;i<32;++i)
            rows.add(row(legacy,seed,smear,perlin,points.nextDouble(-1024,1024),points.nextDouble(-1024,1024),points.nextDouble(-1024,1024)));
        }
    Files.write(Path.of(args[0]), rows);
  }
  static String row(boolean legacy,long seed,double smear,SmearedPerlinNoise n,double x,double y,double z) {
    return String.format(Locale.ROOT,"MC_SMEARED_PERLIN %s %d %016x %016x %016x %016x %08x",
       legacy?"legacy":"xoroshiro",seed,Double.doubleToRawLongBits(smear),Double.doubleToRawLongBits(x),
       Double.doubleToRawLongBits(y),Double.doubleToRawLongBits(z),Float.floatToRawIntBits(n.get(x,y,z)));
  }
}

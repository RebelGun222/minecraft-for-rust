import com.mojang.serialization.MapCodec;
import java.lang.reflect.Proxy;
import java.util.ArrayList;
import java.util.Random;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.util.Interval;
import net.minecraft.world.level.levelgen.densityfunction.*;
import net.minecraft.world.level.levelgen.densityfunction.op.upscale.Upscaler;
import net.minecraft.world.level.levelgen.densityfunction.op.upscale.UpscaleFunction;
import net.minecraft.world.level.levelgen.densityfunction.op.upscale.UpscaleFunction.Axis;
import net.minecraft.world.level.levelgen.densityfunction.op.upscale.UpscaleFunction.Mode;

class UpscaleOracle {
    private static java.io.PrintWriter writer;
    record Grid(Mode x, Mode y, Mode z, int sx, int sy, int sz) {}
    static final class Source implements DensityFunction {
        final boolean affine;
        Source(boolean affine) {this.affine = affine;}
        public DensitySampler compileSampler(CompileContext ctx) {
            return new DensitySampler() {
                public float sampleValue(SamplerContext context, int x, int y, int z) {
                    if (affine) return (((float)x * 0.125f - (float)y * 0.75f) + (float)z * 0.03125f) + 1.25f;
                    int h = Integer.rotateLeft(x * 0x9e3779b9, 7) ^ Integer.rotateLeft(y * 0x7f4a7c15, 13) ^ z * 0x85ebca6b;
                    return (float)((h & 0x7fffff) - 0x400000) / 123457f;
                }
                public void sampleVolume(SamplerContext context, DensityBuffer into, DensityVolume region) {
                    DensitySampler.sampleVolumeNaive(context, into, region, this);
                }
            };
        }
        public DensityFunction rewriteChildren(DfRewriteRule rule) { return this; }
        public Interval range() { return Interval.ofSymmetric(Float.MAX_VALUE); }
        public int domainAxes() { return DensityFunction.ALL_AXES; }
        public MapCodec<? extends DensityFunction> codec() { throw new UnsupportedOperationException(); }
    }
    public static void main(String[] args)throws Exception {
        try(var output=new java.io.PrintWriter(java.nio.file.Files.newBufferedWriter(java.nio.file.Path.of(args[0])))){
            writer=output;
            generate();
            if(output.checkError()) throw new java.io.IOException("Could not write upscale fixture");
        }
    }
    private static void generate(){
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var cache = new Upscaler.Cache();
        var compile = (DensityFunction.CompileContext)Proxy.newProxyInstance(UpscaleOracle.class.getClassLoader(),
            new Class<?>[] { DensityFunction.CompileContext.class }, (proxy, method, argv) -> {
                if (method.getName().equals("upscalerCache")) return cache;
                throw new UnsupportedOperationException(method.getName());
            });
        var context = SamplerContext.EMPTY_UNCACHED;
        var grids = new ArrayList<Grid>();
        for (Mode m : Mode.values()) {
            grids.add(new Grid(m, m, m, 4, 8, 4));  // Vanilla ore influence cell sizes.
            grids.add(new Grid(m, m, m, 3, 5, 7));
            grids.add(new Grid(m, m, m, 1, 1, 1));
            grids.add(new Grid(m, m, m, 63, 64, 13));
        }
        for (Mode m : Mode.values()) {
            grids.add(new Grid(m, Mode.INTERPOLATE_LINEAR, Mode.B_SPLINE_CUBIC, 4, 1, 17));
            grids.add(new Grid(Mode.INTERPOLATE_COSINE, m, Mode.NEAREST_NEIGHBOR, 5, 11, 64));
            grids.add(new Grid(Mode.NEAREST_NEIGHBOR, Mode.INTERPOLATE_CUBIC, m, 3, 8, 7));
        }
        var rng = new Random(0x688d42feL);
        for (boolean affine : new boolean[] {false,true}) for (Grid g : grids) {
            var f = new UpscaleFunction(new Source(affine), new Axis(g.x,g.sx), new Axis(g.y,g.sy), new Axis(g.z,g.sz));
            var sampler = f.compileSampler(compile);
            for (var p : new int[][] {{0,0,0},{-1,-1,-1},{1,1,1},{g.sx,-g.sy,g.sz},{g.sx-1,-g.sy+1,g.sz-1},
                    {-2*g.sx-1,2*g.sy+1,-2*g.sz+1},{-g.sx,0,1},{0,-g.sy,-1},{0,0,g.sz-1},
                    {30_000_000,-64,-30_000_000},{-29_999_999,319,29_999_999}})
                output(g,affine,p,sampler,context);
            for (int i=0;i<36;i++)
                output(g,affine,new int[]{rng.nextInt(-5000,5001),rng.nextInt(-640,641),rng.nextInt(-5000,5001)},sampler,context);
        }
        // Every possible rational phase of the cosine axis under the codec's
        // cell-size bound. The unaligned Y axis keeps the general path.
        for(int cell=1;cell<=64;cell++) {
            var g=new Grid(Mode.INTERPOLATE_COSINE,Mode.INTERPOLATE_LINEAR,Mode.NEAREST_NEIGHBOR,cell,2,1);
            var f=new UpscaleFunction(new Source(false),new Axis(g.x,g.sx),new Axis(g.y,g.sy),new Axis(g.z,g.sz));
            var sampler=f.compileSampler(compile);
            for(int phase=0;phase<cell;phase++)
                output(g,false,new int[]{phase-cell,37,-12},sampler,context);
        }
    }
    static void output(Grid g, boolean affine, int[] p, DensitySampler s, SamplerContext c) {
        int bits=Float.floatToRawIntBits(s.sampleValue(c,p[0],p[1],p[2]));
        writer.printf(java.util.Locale.ROOT,"MC_UPSCALE %d %s %s %s %d %d %d %d %d %d %08x%n",
            affine?1:0,g.x.getSerializedName(),g.y.getSerializedName(),g.z.getSerializedName(),g.sx,g.sy,g.sz,p[0],p[1],p[2],bits);
    }
}

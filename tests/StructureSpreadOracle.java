import com.google.gson.JsonParser;
import java.io.InputStreamReader;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Random;
import java.util.zip.ZipFile;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.levelgen.LegacyRandomSource;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadStructurePlacement;
import net.minecraft.world.level.levelgen.structure.placement.RandomSpreadType;

class StructureSpreadOracle {
    private static java.io.PrintWriter writer;
    record Grid(String name, int spacing, int separation, int salt, RandomSpreadType type) {}
    static final String DIRECTORY = "data/minecraft/worldgen/structure_set/";
    static final long[] SEEDS = {0, 1, -1, 12345, 8675309, Long.MIN_VALUE, Long.MAX_VALUE,
                                  186643064605892L, -7054185935798710123L};
    static RandomSpreadType type(String s) {
        return s.equals("triangular") ? RandomSpreadType.TRIANGULAR : RandomSpreadType.LINEAR;
    }
    static void chunk(Grid g, long seed, int x, int z) {
        var placement = new RandomSpreadStructurePlacement(g.spacing, g.separation, g.type, g.salt);
        var selected = placement.getPotentialStructureChunk(seed, x, z);
        writer.printf(java.util.Locale.ROOT, "MC_SPREAD %s %s %d %d %d %d %d %d %d %d%n",
            g.name, g.type.getSerializedName(), g.spacing, g.separation, g.salt, seed, x, z,
            selected.x(), selected.z());
    }
    public static void main(String[] args) throws Exception {
        try(var output=new java.io.PrintWriter(java.nio.file.Files.newBufferedWriter(java.nio.file.Path.of(args[1])))){
            writer=output;
            generate(args[0]);
            if(output.checkError()) throw new java.io.IOException("Could not write structure spread fixture");
        }
    }
    private static void generate(String file) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var grids = new ArrayList<Grid>();
        try (var jar = new ZipFile(file)) {
            for (var entry : jar.stream().filter(e -> e.getName().startsWith(DIRECTORY)
                    && e.getName().endsWith(".json")).sorted(java.util.Comparator.comparing(java.util.zip.ZipEntry::getName)).toList()) {
                try (var reader = new InputStreamReader(jar.getInputStream(entry), StandardCharsets.UTF_8)) {
                    var p = JsonParser.parseReader(reader).getAsJsonObject().getAsJsonObject("placement");
                    if (!"minecraft:random_spread".equals(p.get("type").getAsString())) continue;
                    grids.add(new Grid(entry.getName().substring(DIRECTORY.length(), entry.getName().length()-5),
                        p.get("spacing").getAsInt(), p.get("separation").getAsInt(), p.get("salt").getAsInt(),
                        type(p.has("spread_type") ? p.get("spread_type").getAsString() : "linear")));
                }
            }
        }
        grids.add(new Grid("synthetic_unit", 1, 0, 0, RandomSpreadType.TRIANGULAR));
        grids.add(new Grid("synthetic_reject", 3, 0, 0, RandomSpreadType.LINEAR));
        grids.add(new Grid("synthetic_power", 128, 64, Integer.MAX_VALUE, RandomSpreadType.TRIANGULAR));
        grids.add(new Grid("synthetic_full", 4096, 0, Integer.MAX_VALUE, RandomSpreadType.LINEAR));
        grids.add(new Grid("synthetic_odd", 4095, 0, 0, RandomSpreadType.TRIANGULAR));
        grids.add(new Grid("synthetic_gap_one", 4096, 4095, 0, RandomSpreadType.LINEAR));
        var input = new Random(0x171b31bcL);
        for (var g : grids) {
            int s = g.spacing;
            for (long seed : SEEDS) {
                for (int[] pos : new int[][] {
                    {0,0}, {-1,-1}, {-s,-s}, {-s-1,s-1}, {s,-s+1}, {2*s,2*s-1}, {-2*s-1,2*s},
                    {-1_875_000,1_875_000}, {1_875_000,-1_875_000},
                    {Integer.MIN_VALUE,Integer.MAX_VALUE}, {Integer.MAX_VALUE,Integer.MIN_VALUE},
                    {Integer.MIN_VALUE,Integer.MIN_VALUE}, {Integer.MAX_VALUE,Integer.MAX_VALUE}}) {
                    chunk(g, seed, pos[0], pos[1]);
                }
                for (int n=0;n<22;n++) chunk(g, seed, input.nextInt(-1_875_000,1_875_001), input.nextInt(-1_875_000,1_875_001));
            }
        }
        for (var t : RandomSpreadType.values()) for (long seed : SEEDS)
            for (int bound : new int[] {1,2,3,7,9,16,24,64,127,128,255,256,1023,1024,4093,4095,4096}) {
                var rng = new LegacyRandomSource(seed);
                for (int n=0;n<10;n++)
                    writer.printf(java.util.Locale.ROOT,"MC_OFFSET %s %d %d %d%n",t.getSerializedName(),seed,bound,t.evaluate(rng,bound));
            }
    }
}

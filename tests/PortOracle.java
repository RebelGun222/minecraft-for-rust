// Runs all independent oracle sections in a single bootstrap of the original JVM.
class PortOracle {
    public static void main(String[] args) throws Exception {
        System.out.println("MC_SUITE position");
        Parity.main(args);
        System.out.println("MC_SUITE collision");
        CollisionOracle.main(new String[0]);
        System.out.println("MC_SUITE targeting");
        TargetOracle.main(new String[0]);
        System.out.println("MC_SUITE spruce_collision");
        CollisionOracle.main(new String[]{"spruce"});
        System.out.println("MC_SUITE spruce_targeting");
        TargetOracle.main(new String[]{"spruce"});
        System.out.println("MC_SUITE models");
        ModelOracle.main(args);
        System.out.println("MC_SUITE weighted");
        WeightedOracle.main(args);
        if (args.length>1) {
            var out=java.nio.file.Path.of(args[1]);
            SaveOracle.main(new String[]{out.resolve("save").toString()});
            BiomeOracle.main(new String[]{args[0],out.resolve("colors").toString(),out.resolve("zoom").toString()});
            LeafTintOracle.main(new String[]{out.resolve("leaf-tints").toString()});
            WorldgenOracle.main(new String[]{out.resolve("worldgen").toString()});
            NamedNoiseOracle.main(new String[]{args[0],out.resolve("named-noise").toString()});
            FlatPresetOracle.main(new String[]{out.resolve("flat-presets").toString()});
            StructureSpreadOracle.main(new String[]{args[0],out.resolve("structure-spread").toString()});
            ScalarDensityOracle.main(new String[]{out.resolve("scalar-density").toString(),"26.4.1"});
            OldBlendedNoiseOracle.main(new String[]{out.resolve("old-blend").toString()});
            SmearedPerlinOracle.main(new String[]{out.resolve("smeared-perlin").toString()});
            FinalDensityOracle.main(new String[]{out.resolve("final-density").toString()});
            FinalDensityOracle.main(new String[]{out.resolve("surface-density").toString(),"surface"});
            BulkDensityOracle.main(new String[]{
                out.resolve("worldgen/base-columns.txt").toString(),out.resolve("column-density").toString()});
            LongSetOracle.main(new String[]{out.resolve("long-set").toString()});
            SimplexOracle.main(new String[]{out.resolve("simplex").toString()});
            BiomeTemperatureOracle.main(new String[]{out.resolve("biome-temperature").toString()});
            WorldgenWrapperOracle.main(new String[]{out.resolve("worldgen-wrapper").toString()});
            BlockPileOracle.main(new String[]{out.resolve("block-pile").toString()});
            BlockColumnOracle.main(new String[]{out.resolve("block-column").toString()});
            UpscaleOracle.main(new String[]{out.resolve("upscale").toString()});
        }
        System.out.println("MC_SUITE done");
    }
}

// Keeps the cross-version comparison to one JVM per game version.
class SharedWorldgenOracle {
    public static void main(String[] args)throws Exception{
        var dir=java.nio.file.Path.of(args[1]);
        java.nio.file.Files.createDirectories(dir);
        NamedNoiseOracle.main(new String[]{args[0],dir.resolve("noise").toString()});
        FlatPresetOracle.main(new String[]{dir.resolve("flat").toString(),dir.resolve("flat-names").toString()});
        StructureSpreadOracle.main(new String[]{args[0],dir.resolve("structures").toString()});
        SimplexOracle.main(new String[]{dir.resolve("simplex").toString()});
        ScalarDensityOracle.main(new String[]{dir.resolve("density").toString()});
        OldBlendedNoiseOracle.main(new String[]{dir.resolve("old-blend").toString()});
        SmearedPerlinOracle.main(new String[]{dir.resolve("smeared-perlin").toString()});
    }
}

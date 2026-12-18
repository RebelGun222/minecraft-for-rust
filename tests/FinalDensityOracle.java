import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.*;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.DensityFunction;

class FinalDensityOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var registries=VanillaRegistries.createWorldLookup();
        var noises=registries.lookupOrThrow(Registries.NOISE);
        var densities=registries.lookupOrThrow(Registries.DENSITY_FUNCTION);
        var settings=registries.lookupOrThrow(Registries.NOISE_SETTINGS);
        String[][] nodes={
            {"overworld","overworld/final_density"},
            {"overworld","overworld/caves/entrances"},
            {"overworld","overworld/caves/spaghetti_2d"},
            {"large_biomes","overworld_large_biomes/final_density"},
            {"amplified","overworld_amplified/final_density"}
        };
        if(args.length>1&&args[1].equals("surface")){
            nodes=new String[][]{
                {"overworld","overworld/preliminary_surface_level"},
                {"overworld","overworld/chunk_surface_level"},
                {"large_biomes","overworld_large_biomes/preliminary_surface_level"},
                {"large_biomes","overworld_large_biomes/chunk_surface_level"},
                {"amplified","overworld_amplified/preliminary_surface_level"},
                {"amplified","overworld_amplified/chunk_surface_level"}
            };
        }
        int[][] anchors={
            {0,-64,0},{0,-63,0},{0,-1,0},{0,0,0},{0,1,0},{0,62,0},{0,63,0},
            {0,64,0},{0,65,0},{0,127,0},{0,255,0},{0,319,0},{0,320,0},
            {-1,-64,-1},{-16,-1,16},{15,0,-15},{16,15,-16},{17,16,-17},
            {-17,63,17},{-32,64,-32},{-33,65,33},{32,319,32},{-32,320,-32},
            {12345,-17,-76543},{-102400,96,131072},{1000000,8,-1000000},
            {29999999,0,-29999999},{-30000000,128,30000000}
        };
        var rows=new ArrayList<String>();
        for(var pair:nodes){
            var preset=pair[0];
            var id=Identifier.withDefaultNamespace(pair[1]);
            var noiseSettings=settings.getOrThrow(ResourceKey.create(Registries.NOISE_SETTINGS,
                Identifier.withDefaultNamespace(preset))).value();
            var density=densities.getOrThrow(ResourceKey.create(Registries.DENSITY_FUNCTION,id)).value();
            for(long seed:new long[]{0,1,-1,12345,-987654321,Long.MIN_VALUE,Long.MAX_VALUE}){
                var state=RandomState.createForTesting(noises,seed,noiseSettings);
                for(int[] p:anchors)rows.add(row(preset,id,seed,state,density,p[0],p[1],p[2]));
                var coords=new SplittableRandom(71249599);
                for(int i=0;i<100;i++){
                    int radius=switch(i%3){case 0->64;case 1->8192;default->30000000;};
                    rows.add(row(preset,id,seed,state,density,coords.nextInt(-radius,radius),coords.nextInt(-64,321),coords.nextInt(-radius,radius)));
                }
            }
        }
        Files.write(Path.of(args[0]),rows);
    }
    static String row(String preset,Identifier id,long seed,RandomState state,DensityFunction density,int x,int y,int z){
        float val=state.sampleBlockValueUncached(density,x,y,z);
        return String.format(Locale.ROOT,"MC_FINAL_DENSITY %s %s %d %d %d %d %08x",
            preset,id,seed,x,y,z,Float.floatToRawIntBits(val));
    }
}

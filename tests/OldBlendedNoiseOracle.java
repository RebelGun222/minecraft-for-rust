import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.*;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.DensityFunction;

class OldBlendedNoiseOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var registries=VanillaRegistries.createWorldLookup();
        var noises=registries.lookupOrThrow(Registries.NOISE);
        var densities=registries.lookupOrThrow(Registries.DENSITY_FUNCTION);
        var settings=registries.lookupOrThrow(Registries.NOISE_SETTINGS);
        var factory="createForTesting";
        try {RandomState.class.getMethod(factory,HolderGetter.class,long.class,NoiseGeneratorSettings.class);}
        catch(NoSuchMethodException absent){factory="create";}
        var construct=RandomState.class.getMethod(factory,HolderGetter.class,long.class,NoiseGeneratorSettings.class);
        var rows=new ArrayList<String>();
        for(String dimension:List.of("overworld","nether","end")){
            var noiseSettings=settings.getOrThrow(ResourceKey.create(Registries.NOISE_SETTINGS,
                Identifier.withDefaultNamespace(dimension))).value();
            var density=densities.getOrThrow(ResourceKey.create(Registries.DENSITY_FUNCTION,
                Identifier.withDefaultNamespace(dimension+"/base_3d_noise"))).value();
            for(long seed:new long[]{0,1,-1,12345,-987654321,Long.MIN_VALUE,Long.MAX_VALUE}){
                var random=(RandomState)construct.invoke(null,noises,seed,noiseSettings);
                int[][] edges={{0,0,0},{-1,-1,-1},{1,1,1},{15,63,15},{16,64,16},{17,65,17},
                    {-17,-65,17},{-16,-64,16},{-15,-63,15},{-32,319,32},{32,320,-32},{-64,-128,64},{0,255,0},
                    {29999999,0,-29999999},{-30000000,128,30000000},{16777215,63,-16777216},
                    {Integer.MIN_VALUE,Integer.MIN_VALUE,Integer.MAX_VALUE},{Integer.MAX_VALUE,Integer.MAX_VALUE,Integer.MIN_VALUE}};
                for(int[] p:edges) rows.add(row(dimension,seed,random,density,p));
                var coords=new SplittableRandom(71249599);
                for(int i=0;i<128;i++){
                    int radius=switch(i%4){case 0->64;case 1->2048;case 2->65536;default->30000000;};
                    rows.add(row(dimension,seed,random,density,new int[]{
                        coords.nextInt(-radius,radius),coords.nextInt(-128,384),coords.nextInt(-radius,radius)}));
                }
            }
        }
        Files.write(Path.of(args[0]),rows);
    }
    static String row(String dimension,long seed,RandomState random,DensityFunction density,int[] p){
        float val=random.sampleBlockValueUncached(density,p[0],p[1],p[2]);
        return String.format(Locale.ROOT,"MC_OLD_BLEND %s %d %d %d %d %08x",
            dimension,seed,p[0],p[1],p[2],Float.floatToRawIntBits(val));
    }
}

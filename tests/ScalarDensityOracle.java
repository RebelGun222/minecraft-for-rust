import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.HolderGetter;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.*;
import net.minecraft.world.level.levelgen.*;

class ScalarDensityOracle {
    static final List<String> TARGETS=List.of("zero","y","shift_x","shift_z",
        "overworld/continents","overworld/erosion","overworld/ridges","overworld/ridges_folded",
        "overworld/temperature","overworld/vegetation","overworld_large_biomes/continents",
        "overworld_large_biomes/erosion","overworld_large_biomes/temperature","overworld_large_biomes/vegetation",
        "overworld/caves/pillars","overworld/caves/spaghetti_roughness_function",
        "overworld/caves/spaghetti_2d_thickness_modulator","overworld/ore_vein/gap");
    public static void main(String[] args)throws Exception{
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var registries=VanillaRegistries.createWorldLookup();
        var noises=registries.lookupOrThrow(Registries.NOISE);
        var settings=registries.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        var densities=registries.lookupOrThrow(Registries.DENSITY_FUNCTION);
        var factory="createForTesting";
        try {RandomState.class.getMethod(factory,HolderGetter.class,long.class,NoiseGeneratorSettings.class);}
        catch(NoSuchMethodException absent){factory="create";}
        var construct=RandomState.class.getMethod(factory,HolderGetter.class,long.class,NoiseGeneratorSettings.class);
        var rows=new ArrayList<String>();
        for(long seed:new long[]{0L,1L,-1L,12345L,Long.MIN_VALUE,Long.MAX_VALUE,1891623539983467248L}){
            var random=(RandomState)construct.invoke(null,noises,seed,settings);
            for(String name:TARGETS){
                var id=Identifier.withDefaultNamespace(name);
                var function=densities.getOrThrow(ResourceKey.create(Registries.DENSITY_FUNCTION,id)).value();
                for(int i=0;i<64;i++){
                    int x=i*571%1589-794+(i%13==0?16777248:0);
                    int y=i*311%513-110;
                    int z=i*367%953-477-(i%17==0?16777216:0);
                    var sample=random.sampleBlockValueUncached(function,x,y,z);
                    rows.add(seed+" "+id+" "+x+" "+y+" "+z+" "+Integer.toHexString(Float.floatToIntBits(sample)));
                }
            }
        }
        Files.write(Path.of(args[0]),rows);
    }
}

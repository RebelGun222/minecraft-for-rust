import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.server.Bootstrap;
import net.minecraft.util.context.ContextMap;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.densityfunction.*;
import net.minecraft.world.level.levelgen.presets.WorldPresets;

class BulkDensityOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var registry=VanillaRegistries.createWorldLookup();
        var settings=registry.lookupOrThrow(Registries.NOISE_SETTINGS).getOrThrow(NoiseGeneratorSettings.OVERWORLD).value();
        var generator=(NoiseBasedChunkGenerator)WorldPresets.getNormalOverworld(registry).generator();
        var height=LevelHeightAccessor.create(-64,384);
        var noise=registry.lookupOrThrow(Registries.NOISE);
        var root=settings.noiseRouter().finalDensity();
        var bounds=settings.noiseSettings().clampToHeightAccessor(height);
        // Use the official getBaseColumn volume/context and inspect the resulting buffer.
        var create=NoiseBasedChunkGenerator.class.getDeclaredMethod("createNoiseChunk",
            RandomState.class,DensityVolume.class,ContextMap.class);
        create.setAccessible(true);
        var field=NoiseChunk.class.getDeclaredField("densityBuffer");
        field.setAccessible(true);
        var states=new HashMap<Long,RandomState>();
        try (var out=Files.newBufferedWriter(Path.of(args[1]))) {
            for(String line:Files.readAllLines(Path.of(args[0]))){
                var tokens=line.split(" ");
                long seed=Long.parseLong(tokens[0]);
                int x=Integer.parseInt(tokens[1]),z=Integer.parseInt(tokens[2]);
                var state=states.computeIfAbsent(seed,v->RandomState.createForGenerator(noise,v,generator,height));
                var volume=new DensityVolume(1,bounds.height(),1,x,bounds.minY(),z);
                try(var chunk=(NoiseChunk)create.invoke(generator,state,volume,ContextMap.EMPTY)){
                    var buffer=(DensityBuffer)field.get(chunk);
                    var col=chunk.prepareColumn(0,0);
                    if(buffer.size()!=384||col.sizeY()!=384||col.minBlockY()!=-64)throw new AssertionError();
                    for(int i=0;i<384;i++){
                        int y=volume.blockY(i);
                        int bulk=Float.floatToRawIntBits(buffer.get(volume.indexUnchecked(0,i,0)));
                        int scalar=Float.floatToRawIntBits(state.sampleBlockValueUncached(root,x,y,z));
                        out.write(String.format(Locale.ROOT,"MC_BULK_DENSITY_ROW %d %d %d %d %08x %08x %d%n",
                            seed,x,y,z,bulk,scalar,col.isSolid(y)?1:0));
                    }
                }
            }
        }
    }
}

import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.dimension.DimensionType;

class FlatPresetOracle {
    public static void main(String[] args)throws Exception{
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var rows=new ArrayList<String>();
        var semantic=new ArrayList<String>();
        rows.add("max "+DimensionType.Y_SIZE);
        var lookup=VanillaRegistries.createWorldLookup().lookupOrThrow(Registries.FLAT_LEVEL_GENERATOR_PRESET);
        var definitions=lookup.listElements().sorted(Comparator.comparing(e->e.key().identifier().toString())).toList();
        for(var e:definitions){
            var s=e.value().settings();
            s.updateLayers();
            var row=new StringBuilder(e.key().identifier().toString())
                .append(' ').append(s.getBiome().unwrapKey().orElseThrow().identifier());
            var layers=new StringBuilder(row);
            for(var layer:s.getLayers()){
                row.append(' ').append(Block.getId(layer));
                layers.append(' ').append(net.minecraft.core.registries.BuiltInRegistries.BLOCK.getKey(layer.getBlock()));
                var props=new TreeMap<String,String>();
                layer.getValues().forEach(v->props.put(v.property().getName(),v.valueName()));
                for(var entry:props.entrySet()) layers.append(';').append(entry.getKey()).append('=').append(entry.getValue());
            }
            rows.add(row.toString());
            semantic.add(layers.toString());
        }
        Files.write(Path.of(args[0]),rows);
        if(args.length>1) Files.write(Path.of(args[1]),semantic);
    }
}

import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.*;
import net.minecraft.world.level.biome.*;

class BiomeTemperatureOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var biomes=VanillaRegistries.createWorldLookup().lookupOrThrow(Registries.BIOME);
        var uncached=Biome.class.getDeclaredMethod("getHeightAdjustedTemperature",BlockPos.class,int.class);
        var cached=Biome.class.getDeclaredMethod("getTemperature",BlockPos.class,int.class);
        var climate=Biome.class.getDeclaredField("climateSettings");
        for(var member:List.of(uncached,cached,climate))member.setAccessible(true);
        var rows=new ArrayList<String>();
        for(String name:List.of("frozen_ocean","deep_frozen_ocean","frozen_river","windswept_hills","plains","desert","snowy_plains")){
            var biome=biomes.getOrThrow(ResourceKey.create(Registries.BIOME,Identifier.withDefaultNamespace(name))).value();
            var settings=climate.get(biome);
            var modifierMethod=settings.getClass().getDeclaredMethod("temperatureModifier");
            modifierMethod.setAccessible(true);
            var modifier=(Biome.TemperatureModifier)modifierMethod.invoke(settings);
            var old=new ArrayList<BlockPos>();
            var random=new SplittableRandom(302516);
            for(int i=0;i<2304;i++){
                int level=switch(i%5){case 0->31;case 1->63;case 2->80;case 3->0;default->-32;};
                BlockPos pos;
                if(i%11==10&&!old.isEmpty()){
                    pos=old.get(0);
                }else if(i>1300&&i%13==12){
                    pos=old.get((i-1017)%old.size());
                }else{
                    int extent=switch(i%3){case 0->200;case 1->32768;default->30000000;};
                    int y=i%2==0?level+17+(i%7)-3:random.nextInt(-64,500);
                    pos=new BlockPos(random.nextInt(-extent,extent),y,random.nextInt(-extent,extent));
                    old.add(pos);
                }
                float m=modifier.modifyTemperature(pos,biome.getBaseTemperature());
                float u=(float)uncached.invoke(biome,pos,level);
                float c=(float)cached.invoke(biome,pos,level);
                rows.add(String.format(Locale.ROOT,"%s %s %08x %d %d %d %d %08x %08x %08x %s",
                    name,modifier.getSerializedName(),Float.floatToRawIntBits(biome.getBaseTemperature()),
                    pos.getX(),pos.getY(),pos.getZ(),level,Float.floatToRawIntBits(m),Float.floatToRawIntBits(u),
                    Float.floatToRawIntBits(c),biome.getPrecipitationAt(pos,level).name()));
            }
        }
        Files.write(Path.of(args[0]),rows);
    }
}

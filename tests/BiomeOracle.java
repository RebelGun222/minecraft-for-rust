import java.nio.file.*;
import java.util.*;
import java.util.jar.*;
import javax.imageio.ImageIO;
import com.google.gson.JsonParser;
import com.mojang.serialization.JsonOps;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.*;
import net.minecraft.world.level.biome.*;

class BiomeOracle {
    static int[] pixels(JarFile jar,String file)throws Exception{
        try(var stream=jar.getInputStream(jar.getJarEntry("assets/minecraft/textures/colormap/"+file+".png"))){
            return ImageIO.read(stream).getRGB(0,0,256,256,null,0,256);
        }
    }
    public static void main(String[] args)throws Exception{
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var rows=new ArrayList<String>();
        try(var jar=new JarFile(args[0])){
            GrassColor.init(pixels(jar,"grass"));
            FoliageColor.init(pixels(jar,"foliage"));
            DryFoliageColor.init(pixels(jar,"dry_foliage"));
            for(var entry:jar.stream().filter(e->e.getName().startsWith("data/minecraft/worldgen/biome/") && e.getName().endsWith(".json")).toList()){
                String biome="minecraft:"+entry.getName().substring("data/minecraft/worldgen/biome/".length(),entry.getName().length()-5);
                try(var in=new java.io.InputStreamReader(jar.getInputStream(entry),java.nio.charset.StandardCharsets.UTF_8)){
                    var json=JsonParser.parseReader(in).getAsJsonObject();
                    json.remove("attributes");
                    Biome b=Biome.NETWORK_CODEC.parse(JsonOps.INSTANCE,json).getOrThrow();
                    int limit=b.getSpecialEffects().grassColorModifier()==BiomeSpecialEffects.GrassColorModifier.SWAMP?1024:8;
                    for(int i=0;i<limit;i++){
                        int x=i*71%3001-1500,z=i*19%2477-1238;
                        rows.add(String.format(Locale.ROOT,"%s %d %d %06x %06x %06x %06x",biome,x,z,
                            b.getGrassColor(x,z)&0xffffff,b.getFoliageColor()&0xffffff,b.getDryFoliageColor()&0xffffff,b.getWaterColor()&0xffffff));
                    }
                }
            }
        }
        Files.write(Path.of(args[1]),rows);
        var zoomRows=new ArrayList<String>();
        var random=new Random(948372L);
        for(long seed:new long[]{0,-1,9001,Long.MIN_VALUE,Long.MAX_VALUE}){
            int[] found=new int[3];
            var manager=new BiomeManager((x,y,z)->{found[0]=x;found[1]=y;found[2]=z;return null;},BiomeManager.obfuscateSeed(seed));
            for(int i=0;i<1024;i++){
                int x=random.nextInt(-30000000,30000000),y=random.nextInt(-64,320),z=random.nextInt(-30000000,30000000);
                manager.getBiome(x,y,z);
                zoomRows.add(seed+" "+x+" "+y+" "+z+" "+found[0]+" "+found[1]+" "+found[2]);
            }
        }
        Files.write(Path.of(args[2]),zoomRows);
    }
}

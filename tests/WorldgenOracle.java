import java.nio.file.*;
import java.util.*;
import java.security.MessageDigest;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.world.level.LevelHeightAccessor;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.presets.WorldPresets;

class WorldgenOracle {
    public static void main(String[] args)throws Exception{
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var out=Path.of(args[0]);
        Files.createDirectories(out);
        var seedRows=new ArrayList<String>();
        var randomRows=new ArrayList<String>();
        var columns=new ArrayList<String>();
        var perlinRows=new ArrayList<String>();
        var samples=new ArrayList<String>(List.of(""," ","\t\r","0","-0","+0","-1","00061",
            "9223372036854775807","-9223372036854775808","9223372036854775808","-9223372036854775809",
            "  🧭 Лес  ","\u00a0123\u00a0","🚀","abc","1_000","０１２３","١٢٣",
            "𝟏𝟐𝟑","+٣٣","−5","\u0000-1\r"));
        for(int i=0;i<65536;i++) {
            if(Character.digit((char)i,10)==0) samples.add(""+(char)i+(char)(i+9));
        }
        for(var s:samples){
            var n=WorldOptions.parseSeed(s);
            seedRows.add(HexFormat.of().formatHex(s.getBytes(java.nio.charset.StandardCharsets.UTF_8))+"\t"+(n.isPresent()?n.getAsLong():"empty"));
        }
        var registry=VanillaRegistries.createWorldLookup();
        var generator=WorldPresets.getNormalOverworld(registry).generator();
        var height=LevelHeightAccessor.create(-64,384);
        var coords=new int[][]{{0,0},{15,15},{16,16},{-1,-1},{-16,-17},{256,-512},{-1025,2049},{3000,71}};
        for(long seed:new long[]{0L,1L,-1L,12345L,Long.MIN_VALUE,Long.MAX_VALUE,1891623539983467248L}){
            var rnd=new XoroshiroRandomSource(seed);
            for(int i=0;i<64;i++){
                randomRows.add("long "+seed+" "+i+" "+rnd.nextLong());
            }
            rnd=new XoroshiroRandomSource(seed);
            for(int i=0;i<64;i++){
                int bound=new int[]{1,2,3,7,32,31,1073741825,Integer.MAX_VALUE}[i%8];
                randomRows.add("bound "+seed+" "+bound+" "+rnd.nextInt(bound));
            }
            var p=new XoroshiroRandomSource(seed).forkPositional();
            for(String key:List.of("minecraft:temperature","minecraft:continentalness","minecraft:erosion","minecraft:aquifer","octave_-7")){
                var source=p.fromHashOf(key);
                randomRows.add("hash "+seed+" "+key+" "+source.nextLong());
            }
            for(var pos:coords){
                var source=p.at(pos[0],64,pos[1]);
                randomRows.add("pos "+seed+" "+pos[0]+" "+pos[1]+" "+source.nextLong());
            }

            var perlin=new net.minecraft.world.level.levelgen.synth.PerlinNoise(new XoroshiroRandomSource(seed));
            for(int i=0;i<128;i++){
                double x=(i*67%79-38)/7.0+(i%3==0?16777216.0:0);
                double y=(i*97%63-31)/11.0;
                double z=(i*107%125-62)/3.0-(i%5==0?33554432.0:0);
                perlinRows.add(seed+" "+x+" "+y+" "+z+" "+Integer.toHexString(Float.floatToIntBits(perlin.get(x,y,z))));
            }
            var random=RandomState.createForGenerator(registry.lookupOrThrow(Registries.NOISE),seed,generator,height);
            for(var pos:coords){
                var c=generator.getBaseColumn(pos[0],pos[1],height,random);
                var digest=MessageDigest.getInstance("SHA-256");
                for(int y=height.getMinY();y<=height.getMaxY();y++){
                    // isSolid/getBlock take world Y, not the offset into this column.
                    int id=c.isSolid(y)?-1:Block.getId(c.getBlock(y));
                    digest.update((byte)(id>>>24));digest.update((byte)(id>>>16));digest.update((byte)(id>>>8));digest.update((byte)id);
                }
                columns.add(seed+" "+pos[0]+" "+pos[1]+" "+c.topBlockY()+" "+HexFormat.of().formatHex(digest.digest()));
            }
        }
        Files.write(out.resolve("seeds.tsv"),seedRows);
        Files.write(out.resolve("random.txt"),randomRows);
        Files.write(out.resolve("base-columns.txt"),columns);
        Files.write(out.resolve("perlin.txt"),perlinRows);
    }
}

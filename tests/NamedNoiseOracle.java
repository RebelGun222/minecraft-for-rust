import java.nio.charset.StandardCharsets;
import java.nio.file.*;
import java.util.*;
import java.util.jar.*;
import com.google.gson.JsonParser;
import com.mojang.serialization.JsonOps;
import net.minecraft.SharedConstants;
import net.minecraft.world.level.levelgen.XoroshiroRandomSource;
import net.minecraft.world.level.levelgen.synth.NormalNoise;

class NamedNoiseOracle {
    static final String PREFIX="data/minecraft/worldgen/noise/";
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        var out=new ArrayList<String>();
        try(var jar=new JarFile(args[0])){
            var paths=jar.stream().map(JarEntry::getName)
                .filter(p->p.startsWith(PREFIX)&&p.endsWith(".json")).sorted().toList();
            for(String file:paths){
                var id="minecraft:"+file.substring(PREFIX.length(),file.length()-5);
                NormalNoise settings;
                try(var reader=new java.io.InputStreamReader(jar.getInputStream(jar.getJarEntry(file)),StandardCharsets.UTF_8)){
                    settings=NormalNoise.DIRECT_CODEC.parse(JsonOps.INSTANCE,JsonParser.parseReader(reader)).getOrThrow();
                }
                for(long seed:new long[]{0L,1L,-1L,12345L,Long.MIN_VALUE,Long.MAX_VALUE,1891623539983467248L}){
                    var sampler=settings.create(new XoroshiroRandomSource(seed).forkPositional().fromHashOf(id));
                    for(int i=0;i<16;i++){
                        double x=(i*31493%500009-250004)/19.0+(i%5==0?16777216.0:0);
                        double y=(i*79%384-64)/2.0;
                        double z=(i*19211%71117-35558)/23.0-(i%7==0?33554432.0:0);
                        var bits=Float.floatToIntBits(sampler.get(x,y,z));
                        out.add(id+" "+seed+" "+x+" "+y+" "+z+" "+Integer.toHexString(bits));
                    }
                }
            }
        }
        Files.write(Path.of(args[1]),out);
    }
}

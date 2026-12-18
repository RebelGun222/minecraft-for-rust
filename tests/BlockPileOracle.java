import java.nio.file.*;
import java.util.*;
import java.lang.reflect.Proxy;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.*;
import net.minecraft.util.RandomSource;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.feature.BlockPileFeature;

class BlockPileOracle {
    static final int MIN_Y=-64;
    static final int HEIGHT=384;
    static String xyz(BlockPos p){return p.getX()+","+p.getY()+","+p.getZ();}
    static class Scene {
        final BlockPos origin;
        final String mode;
        final Map<Long,BlockState> changed=new HashMap<>();
        final List<String> operations=new ArrayList<>();
        Scene(BlockPos origin,String mode){this.origin=origin;this.mode=mode;}
        BlockState get(BlockPos p){
            var replacement=changed.get(p.asLong());
            if(replacement!=null)return replacement;
            int x=p.getX()-origin.getX(), y=p.getY()-origin.getY(), z=p.getZ()-origin.getZ();
            if(y<-1)return Blocks.STONE.defaultBlockState();
            if(y==-1){
                if(mode.equals("unsupported"))return Blocks.AIR.defaultBlockState();
                if(mode.equals("path"))return Blocks.DIRT_PATH.defaultBlockState();
                if(mode.equals("mixed"))return switch(Math.floorMod(3*x+z,4)){
                    case 0->Blocks.STONE.defaultBlockState();
                    case 1->Blocks.DIRT_PATH.defaultBlockState();
                    case 2->Blocks.AIR.defaultBlockState();
                    default->Blocks.GLASS_PANE.defaultBlockState();
                };
                return Blocks.STONE.defaultBlockState();
            }
            if(mode.equals("blocked")&&Math.floorMod(x+z+y,3)==0) return Blocks.STONE.defaultBlockState();
            return Blocks.AIR.defaultBlockState();
        }
        WorldGenLevel proxy(){
            return (WorldGenLevel)Proxy.newProxyInstance(WorldGenLevel.class.getClassLoader(),new Class<?>[]{WorldGenLevel.class},
                (self,method,args)->switch(method.getName()){
                    case "getMinY"->MIN_Y;
                    case "getHeight"->HEIGHT;
                    case "getMaxY"->MIN_Y+HEIGHT-1;
                    case "getBlockState"->{
                        var p=(BlockPos)args[0];var state=get(p);
                        operations.add("G,"+xyz(p)+","+state);
                        yield state;
                    }
                    case "isEmptyBlock"->{
                        var p=(BlockPos)args[0];boolean yes=get(p).isAir();
                        operations.add("E,"+xyz(p)+","+(yes?1:0));
                        yield yes;
                    }
                    case "setBlock"->{
                        var p=(BlockPos)args[0];var state=(BlockState)args[1];int flags=(int)args[2];
                        boolean allowed=!mode.equals("reject_writes")||Math.floorMod(p.getX()-origin.getX(),2)==0;
                        if(allowed)changed.put(p.asLong(),state);
                        operations.add("W,"+xyz(p)+","+flags+","+(allowed?1:0)+","+state);
                        yield allowed;
                    }
                    default->throw new AssertionError("Unexpected WorldGenLevel call: "+method);
                });
        }
    }
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var features=VanillaRegistries.createWorldLookup().lookupOrThrow(Registries.FEATURE);
        try(var out=Files.newBufferedWriter(Path.of(args[0]))){
            for(String name:List.of("pile_hay","pile_ice","pile_melon","pile_pumpkin","pile_snow")){
                var feature=(BlockPileFeature)features.getOrThrow(ResourceKey.create(Registries.FEATURE,Identifier.withDefaultNamespace(name))).value();
                for (String rngKind:List.of("legacy","modern"))
                    for(long seed:new long[]{0,1,-1,12345,-987654321,Long.MIN_VALUE,Long.MAX_VALUE})
                        for(BlockPos origin:List.of(new BlockPos(0,63,0),new BlockPos(-16,MIN_Y+4,15),new BlockPos(15,MIN_Y+5,-1),
                                new BlockPos(-29999996,127,29999996),new BlockPos(31,319,-33)))
                            for(String mode:List.of("solid","unsupported","path","mixed","blocked","reject_writes")){
                                var scene=new Scene(origin,mode);
                                RandomSource rng=rngKind.equals("legacy")?new LegacyRandomSource(seed):new XoroshiroRandomSource(seed);
                                boolean result=feature.place(scene.proxy(),null,rng,origin);
                                long tail=rng.nextLong();
                                out.write(name+"\t"+rngKind+"\t"+seed+"\t"+xyz(origin)+"\t"+mode+"\t"+
                                    (result?1:0)+"\t"+tail+"\t"+String.join(";",scene.operations)+"\n");
                            }
            }
        }
    }
}

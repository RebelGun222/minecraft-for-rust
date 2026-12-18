import java.nio.file.*;
import java.util.*;
import java.lang.reflect.Proxy;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.server.RegistryLayer;
import net.minecraft.tags.TagLoader;
import net.minecraft.tags.TagKey;
import net.minecraft.server.packs.PackType;
import net.minecraft.server.packs.repository.ServerPacksSource;
import net.minecraft.server.packs.resources.MultiPackResourceManager;
import net.minecraft.core.BlockPos;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.Registries;
import net.minecraft.data.registries.VanillaRegistries;
import net.minecraft.resources.*;
import net.minecraft.util.RandomSource;
import net.minecraft.util.valueproviders.ConstantInt;
import net.minecraft.util.valueproviders.UniformInt;
import net.minecraft.world.level.WorldGenLevel;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.levelgen.*;
import net.minecraft.world.level.levelgen.blockpredicates.BlockPredicate;
import net.minecraft.world.level.levelgen.feature.BlockColumnFeature;
import net.minecraft.world.level.levelgen.feature.stateproviders.BlockStateProvider;

class BlockColumnOracle {
    static final int MIN_Y=-64;
    static final int HEIGHT=384;
    static String xyz(BlockPos p){return p.getX()+","+p.getY()+","+p.getZ();}
    static class Scene {
        final BlockPos origin;
        final Direction direction;
        final String mode;
        final boolean kelp;
        final Map<Long,BlockState> changed=new HashMap<>();
        final List<String> operations=new ArrayList<>();
        Scene(BlockPos origin,Direction direction,String mode,boolean kelp){this.origin=origin;this.direction=direction;this.mode=mode;this.kelp=kelp;}
        int distance(BlockPos p){
            return (p.getX()-origin.getX())*direction.getStepX()+(p.getY()-origin.getY())*direction.getStepY()+(p.getZ()-origin.getZ())*direction.getStepZ();
        }
        BlockState get(BlockPos p){
            var replacement=changed.get(p.asLong());
            if(replacement!=null)return replacement;
            int k=distance(p);
            if(mode.equals("wall_at_origin")&&k==0 || mode.equals("wall_first")&&k==1 ||
               mode.equals("wall_second")&&k==2 || mode.equals("wall_fourth")&&k==4 ||
               mode.equals("world_height")&&(p.getY()<MIN_Y||p.getY()>=MIN_Y+HEIGHT))
                return Blocks.STONE.defaultBlockState();
            return kelp?Blocks.WATER.defaultBlockState():Blocks.AIR.defaultBlockState();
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
                        boolean allowed=!mode.equals("reject_writes")||Math.floorMod(distance(p),2)==0;
                        if(allowed)changed.put(p.asLong(),state);
                        operations.add("W,"+xyz(p)+","+flags+","+(allowed?1:0)+","+state);
                        yield allowed;
                    }
                    default->throw new AssertionError("Unexpected WorldGenLevel call: "+method);
                });
        }
    }
    static BlockColumnFeature synthetic(boolean tip) {
        return new BlockColumnFeature(List.of(
            BlockColumnFeature.layer(UniformInt.of(1,3), BlockStateProvider.of(Blocks.DIRT)),
            BlockColumnFeature.layer(ConstantInt.of(2), BlockStateProvider.of(Blocks.SAND)),
            BlockColumnFeature.layer(ConstantInt.of(1), BlockStateProvider.of(Blocks.MELON))),
            Direction.EAST,BlockPredicate.ONLY_IN_AIR_PREDICATE,tip);
    }
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var features=VanillaRegistries.createWorldLookup().lookupOrThrow(Registries.FEATURE);
        var vanilla=ServerPacksSource.createVanillaTrustedRepository();
        vanilla.reload();
        vanilla.setSelected(List.of("vanilla"));
        var layers=RegistryLayer.createRegistryAccess();
        try(var resources=new MultiPackResourceManager(PackType.SERVER_DATA,vanilla.openAllSelected())){
            for(var pending:TagLoader.loadTagsForExistingRegistries(resources,layers.getLayer(RegistryLayer.STATIC))){
                if(pending.key().equals(Registries.BLOCK))pending.apply();
            }
        }
        var air=TagKey.create(Registries.BLOCK,Identifier.withDefaultNamespace("air"));
        if(!Blocks.AIR.defaultBlockState().is(air)||Blocks.STONE.defaultBlockState().is(air))
            throw new AssertionError("Vanilla block tags were not bound");
        try(var out=Files.newBufferedWriter(Path.of(args[0]))){
            for(String name:List.of("cactus","cave_vine","cave_vine_in_moss","kelp","sugar_cane","twisting_vines","probe_base","probe_tip","probe_zero")){
                var feature=switch(name){
                    case "probe_base"->synthetic(false);
                    case "probe_tip"->synthetic(true);
                    case "probe_zero"->BlockColumnFeature.simple(ConstantInt.of(0),BlockStateProvider.of(Blocks.STONE));
                    default->(BlockColumnFeature)features.getOrThrow(ResourceKey.create(Registries.FEATURE,Identifier.withDefaultNamespace(name))).value();
                };
                for (String rngKind:List.of("legacy","modern"))
                    for(long seed:new long[]{0,1,-1,12345,-987654321,Long.MIN_VALUE,Long.MAX_VALUE})
                        for(BlockPos origin:List.of(new BlockPos(0,63,0),new BlockPos(-16,MIN_Y,15),
                                new BlockPos(-29999996,127,29999996),new BlockPos(31,319,-33)))
                            for(String mode:List.of("open","wall_at_origin","wall_first","wall_second","wall_fourth","world_height","reject_writes")){
                                var scene=new Scene(origin,feature.direction(),mode,name.equals("kelp"));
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

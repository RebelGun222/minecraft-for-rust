import java.nio.file.*;
import java.util.*;
import java.lang.reflect.Proxy;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.client.color.block.BlockColors;
import net.minecraft.client.renderer.BiomeColors;
import net.minecraft.client.renderer.block.BlockAndTintGetter;
import net.minecraft.client.renderer.pipeline.variant.TerrainRenderPipelineVariant;
import net.minecraft.world.level.block.Block;

class LeafTintOracle {
    public static void main(String[] args)throws Exception{
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var colors=BlockColors.createDefault();
        final int mockFoliage=0xff12a5de;
        var world=(BlockAndTintGetter)Proxy.newProxyInstance(LeafTintOracle.class.getClassLoader(),
            new Class<?>[]{BlockAndTintGetter.class},(proxy,method,call)->{
                if(method.getName().equals("getBlockTint") && call[1]==BiomeColors.FOLIAGE_COLOR_RESOLVER)
                    return mockFoliage;
                throw new IllegalStateException("Unexpected tint dependency "+method);
            });
        var rows=new ArrayList<String>();
        rows.add(Float.toString(TerrainRenderPipelineVariant.CUTOUT.alphaCutoutThreshold()));
        for(var state:Block.BLOCK_STATE_REGISTRY){
            var name=BuiltInRegistries.BLOCK.getKey(state.getBlock()).getPath();
            if(!name.endsWith("_leaves")) continue;
            var tint=colors.getTintSource(state,0);
            int rgb=tint==null?0xffffffff:tint.colorInWorld(state,world,BlockPos.ZERO);
            rows.add(String.format(Locale.ROOT,"%d %s %s",Block.getId(state),name,
                rgb==mockFoliage?"foliage":String.format(Locale.ROOT,"%06x",rgb&0xffffff)));
        }
        Files.write(Path.of(args[0]),rows);
    }
}

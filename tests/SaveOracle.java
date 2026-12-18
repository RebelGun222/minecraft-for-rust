import java.nio.file.*;
import java.util.*;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.nbt.*;
import net.minecraft.core.*;
import net.minecraft.world.level.Level;
import net.minecraft.world.level.ChunkPos;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.chunk.PalettedContainer;
import net.minecraft.world.level.chunk.Strategy;
import net.minecraft.world.level.chunk.storage.*;
import net.minecraft.world.level.storage.LevelData;

class SaveOracle {
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        var root=Path.of(args[0]);
        Files.createDirectories(root);
        var registry=new LinkedHashMap<String,List<SortedMap<String,String>>>();
        var ids=new HashMap<String,Integer>();
        var defaults=new HashMap<String,Integer>();
        var rows=new ArrayList<String>();
        for (var state:Block.BLOCK_STATE_REGISTRY) {
            var nbt=NbtUtils.writeBlockState(state);
            var name=nbt.getStringOr("id","");
            var props=new TreeMap<String,String>();
            nbt.getCompoundOrEmpty("properties").forEach((k,v)->props.put(k,v.asString().orElseThrow()));
            int id=Block.getId(state);
            if(state==state.getBlock().defaultBlockState()) defaults.put(name,id);
            var group=registry.computeIfAbsent(name,k->new ArrayList<>());
            int first=ids.computeIfAbsent(name,k->id);
            if(id!=first+group.size()) throw new IllegalStateException("Non-contiguous states for "+name);
            group.add(props);
            rows.add(id+" "+name+" "+String.join(",",props.entrySet().stream().map(e->e.getKey()+"="+e.getValue()).toList()));
        }
        var compact=new ArrayList<String>();
        for (var e:registry.entrySet()) {
            var name=e.getKey();
            var states=e.getValue();
            var line=new StringBuilder(name).append(' ').append(ids.get(name)).append(' ').append(defaults.get(name));
            for(var key:states.getFirst().keySet()){
                var values=states.stream().map(s->s.get(key)).distinct().toList();
                int stride=1;
                while(stride<states.size() && states.get(stride).get(key).equals(values.getFirst())) stride++;
                for(int i=0;i<states.size();i++)
                    if(!states.get(i).get(key).equals(values.get((i/stride)%values.size())))
                        throw new IllegalStateException("Nonuniform property "+name+"/"+key);
                line.append(' ').append(key).append(':').append(stride).append(':').append(String.join(",",values));
            }
            compact.add(line.toString());
        }
        Files.write(root.resolve("registry.txt"),compact);
        Files.write(root.resolve("states.txt"),rows);
        var region=Files.createDirectories(net.minecraft.world.level.dimension.DimensionType.getStorageFolder(Level.OVERWORLD,root).resolve("region"));
        var level=new CompoundTag();
        var data=new CompoundTag();
        NbtUtils.addCurrentDataVersion(data);
        data.putString("LevelName","Java мир 🌳");
        var settings=new CompoundTag();
        settings.putLong("seed",9001);
        data.put("WorldGenSettings",settings);
        var spawn=LevelData.RespawnData.of(Level.OVERWORLD,new BlockPos(-1,66,33),90f,12f);
        data.put("spawn",LevelData.RespawnData.CODEC.encodeStart(NbtOps.INSTANCE,spawn).getOrThrow());
        level.put("Data",data);
        NbtIo.writeCompressed(level,root.resolve("level.dat"));
        var strategy=Strategy.createForBlockStates(Block.BLOCK_STATE_REGISTRY);
        var codec=PalettedContainer.codecRW(BlockState.CODEC,strategy,Blocks.AIR.defaultBlockState());
        var uniform=new PalettedContainer<>(Blocks.STONE.defaultBlockState(),strategy);
        var mixed=new PalettedContainer<>(Blocks.AIR.defaultBlockState(),strategy);
        var surface=new PalettedContainer<>(Blocks.AIR.defaultBlockState(),strategy);
        for(int x=0;x<16;x++) for(int z=0;z<16;z++)
            surface.set(x,0,z,(x%3==0?Blocks.GRASS_BLOCK:Blocks.DIRT).defaultBlockState());
        var all=List.of(Blocks.STONE,Blocks.GRANITE,Blocks.DIORITE,Blocks.ANDESITE,Blocks.GRASS_BLOCK,Blocks.DIRT,Blocks.BEDROCK,
            Blocks.OAK_SLAB,Blocks.OAK_STAIRS,Blocks.SPRUCE_LOG,Blocks.WATER,Blocks.SAND,Blocks.GRAVEL,Blocks.GLASS,Blocks.SNOW_BLOCK,
            Blocks.ICE,Blocks.OAK_PLANKS,Blocks.SPRUCE_PLANKS,Blocks.DEEPSLATE);
        for(int i=0;i<4096;i++){
            var block=all.get(i%all.size());
            var states=block.getStateDefinition().getPossibleStates();
            mixed.set(i&15,i>>8,(i>>4)&15,states.get(i%states.size()));
        }
        var biomes=List.of("minecraft:plains","minecraft:badlands","minecraft:swamp","minecraft:dark_forest");
        var idsForBiomes=new IdMapper<String>();
        biomes.forEach(idsForBiomes::add);
        var biomeStrategy=Strategy.createForBiomes(idsForBiomes);
        var biomeCodec=PalettedContainer.codecRW(com.mojang.serialization.Codec.STRING,biomeStrategy,biomes.getFirst());
        var biomeContainer=new PalettedContainer<>(biomes.getFirst(),biomeStrategy);
        for(int x=0;x<16;x++) for(int y=0;y<16;y++) for(int z=0;z<16;z++) biomeContainer.set(x,y,z,biomes.get(x/4));
        var noiseStrategy=Strategy.createForNoiseBiomes(idsForBiomes);
        var noiseCodec=PalettedContainer.codecRW(com.mojang.serialization.Codec.STRING,noiseStrategy,biomes.getFirst());
        var noise=new PalettedContainer<>(biomes.getFirst(),noiseStrategy);
        for(int x=0;x<4;x++) for(int y=0;y<4;y++) for(int z=0;z<4;z++) noise.set(x,y,z,biomes.get(x));
        var sections=new ListTag();
        for(int y:new int[]{-5,-4,3,4,5}){
            var section=new CompoundTag();
            section.putByte("Y",(byte)y);
            if(y!=-5) section.put("block_states",codec.encodeStart(NbtOps.INSTANCE,
                y==-4?uniform:y==3?surface:y==4?mixed:surface).getOrThrow());
            if(y==3) section.put("noise_biomes",noiseCodec.encodeStart(NbtOps.INSTANCE,noise).getOrThrow());
            else if(y!=-5) section.put("biomes",biomeCodec.encodeStart(NbtOps.INSTANCE,biomeContainer).getOrThrow());
            sections.add(section);
        }
        var chunk=new CompoundTag();
        NbtUtils.addCurrentDataVersion(chunk);
        chunk.putInt("xPos",-1);
        chunk.putInt("zPos",2);
        chunk.putString("Status","minecraft:full");
        chunk.put("sections",sections);
        var pos=new ChunkPos(-1,2);
        try(var file=new RegionFile(new RegionStorageInfo("oracle",Level.OVERWORLD,"chunk"),
            region.resolve("r.-1.0.mca"),region,RegionFileVersion.VERSION_DEFLATE,false)){
            try(var stream=file.getChunkDataOutputStream(pos)){NbtIo.write(chunk,stream);}
        }
        var out=new ArrayList<String>();
        for(int i=0;i<4096;i++) out.add(Integer.toString(Block.getId(mixed.get(i&15,i>>8,(i>>4)&15))));
        Files.write(root.resolve("section.txt"),out);
    }
}

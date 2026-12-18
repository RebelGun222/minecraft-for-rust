// Java 25 with the original 26.4.1 JAR and launcher libraries (including LWJGL natives).
import com.google.gson.*;
import com.mojang.blaze3d.platform.NativeImage;
import com.mojang.math.Quadrant;
import java.io.*;
import java.util.*;
import java.util.zip.ZipFile;
import net.minecraft.SharedConstants;
import net.minecraft.client.model.geom.builders.UVPair;
import net.minecraft.client.renderer.block.dispatch.Variant;
import net.minecraft.client.renderer.texture.SpriteContents;
import net.minecraft.client.renderer.texture.TextureAtlasSprite;
import net.minecraft.client.resources.metadata.animation.FrameSize;
import net.minecraft.client.resources.model.ModelBaker;
import net.minecraft.client.resources.model.cuboid.CuboidFace;
import net.minecraft.client.resources.model.cuboid.FaceBakery;
import net.minecraft.client.resources.model.geometry.BakedQuad;
import net.minecraft.core.Direction;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.resources.Identifier;
import net.minecraft.server.Bootstrap;
import net.minecraft.world.level.block.Block;
import org.joml.Vector3f;
import org.joml.Vector3fc;

class ModelOracle {
    static final Identifier MATERIAL = Identifier.parse("minecraft:block/oak_planks");
    record Face(BakedQuad quad,String texture) {}
    static final class Sprite extends TextureAtlasSprite {
        Sprite(SpriteContents contents) { super(MATERIAL, contents, 16, 16, 0, 0, 0); }
    }
    static final ModelBaker.Interner INTERNER = new ModelBaker.Interner() {
        public Vector3fc vector(Vector3fc v) { return v; }
        public BakedQuad.MaterialInfo materialInfo(BakedQuad.MaterialInfo m) { return m; }
    };
    static JsonObject read(ZipFile jar, String name) throws Exception {
        try (var reader = new InputStreamReader(jar.getInputStream(jar.getEntry("assets/minecraft/"+name+".json")), java.nio.charset.StandardCharsets.UTF_8)) {
            return JsonParser.parseReader(reader).getAsJsonObject();
        }
    }
    static String geom(String model) {return "models/"+model.replace("minecraft:","");}
    static Vector3f xyz(JsonArray v) { return new Vector3f(v.get(0).getAsFloat(),v.get(1).getAsFloat(),v.get(2).getAsFloat()); }
    static Quadrant rotate(JsonObject v,String key) {return Quadrant.parseJson(v.has(key)?v.get(key).getAsInt():0);}
    static Direction name(String n) {return Direction.valueOf(n.toUpperCase(Locale.ROOT));}
    static List<Face> bake(ZipFile jar, JsonObject v, BakedQuad.MaterialInfo mat) throws Exception {
        var model = read(jar,geom(v.get("model").getAsString()));
        var textures = new HashMap<String,String>();
        JsonArray elements = null;
        for (int i=0;i<12;i++) {
            if (model.has("textures")) model.getAsJsonObject("textures").entrySet()
                .forEach(e->textures.putIfAbsent(e.getKey(),e.getValue().getAsString()));
            if (elements==null&&model.has("elements")) elements=model.getAsJsonArray("elements");
            if (!model.has("parent")) break;
            model=read(jar,geom(model.get("parent").getAsString()));
        }
        if (elements==null) throw new IllegalStateException("missing geometry");
        var state = new Variant.SimpleModelState(rotate(v,"x"),rotate(v,"y"),Quadrant.R0,v.has("uvlock")&&v.get("uvlock").getAsBoolean()).asModelState();
        var out = new ArrayList<Face>();
        for (var element : elements) {
            var e = element.getAsJsonObject();
            for (var f : new TreeMap<>(e.getAsJsonObject("faces").asMap()).entrySet()) {
                var j=f.getValue().getAsJsonObject();
                var dir=name(f.getKey());
                var uv=j.getAsJsonArray("uv");
                // oak_planks uses implicit full-face UV on its inherited full cube.
                if (uv==null) uv=JsonParser.parseString("[0,0,16,16]").getAsJsonArray();
                var mapping=new CuboidFace.UVs(uv.get(0).getAsFloat(),uv.get(1).getAsFloat(),uv.get(2).getAsFloat(),uv.get(3).getAsFloat());
                String texture=j.get("texture").getAsString();
                for(int depth=0;depth<12&&texture.startsWith("#");depth++){
                    texture=Objects.requireNonNull(textures.get(texture.substring(1)));
                }
                out.add(new Face(FaceBakery.bakeQuad(INTERNER,xyz(e.getAsJsonArray("from")),xyz(e.getAsJsonArray("to")),mapping,
                    rotate(j,"rotation"),mat,dir,state,null),texture.replace("minecraft:","")));
            }
        }
        return out;
    }
    public static void main(String[] args) throws Exception {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        try (var jar=new ZipFile(args[0]); var sprite=new Sprite(new SpriteContents(MATERIAL,new FrameSize(16,16),new NativeImage(16,16,true)))) {
            var mat=new BakedQuad.MaterialInfo(sprite,null,null,null,null,-1,null,0);
            var variants=new HashMap<String,JsonObject>();
            for(var line: java.nio.file.Files.readAllLines(java.nio.file.Path.of("tests/fixtures/model-families.txt"))) {
                String family=line.strip();
                if (family.isEmpty() || family.startsWith("#")) continue;
                if (!family.matches("[a-z0-9_]+")) throw new IllegalArgumentException("family: "+family);
                variants.put(family,read(jar,"blockstates/"+family).getAsJsonObject("variants"));
            }
            for (var s : Block.BLOCK_STATE_REGISTRY) {
                String block=BuiltInRegistries.BLOCK.getKey(s.getBlock()).getPath();
                if (!variants.containsKey(block)) continue;
                var props=new TreeMap<String,String>();
                s.getValues().forEach(v->{var p=v.property(); if(!p.getName().equals("waterlogged")) props.put(p.getName(),v.valueName());});
                var matches = variants.get(block).keySet().stream().filter(key ->
                    key.isEmpty() || Arrays.stream(key.split(",")).allMatch(clause -> {
                        var pair = clause.split("=", 2);
                        return pair.length==2 && Arrays.asList(pair[1].split("\\|")).contains(props.get(pair[0]));
                    })).toList();
                if (matches.size()!=1) throw new IllegalStateException("ambiguous selector for "+s+" : "+matches);
                String selector=matches.getFirst();
                if (!block.endsWith("_slab")&&!block.endsWith("_stairs")) {
                    var ctx=net.minecraft.world.level.EmptyBlockGetter.INSTANCE;
                    var pos=net.minecraft.core.BlockPos.ZERO;
                    var collision=s.getCollisionShape(ctx,pos);
                    var outline=s.getShape(ctx,pos,net.minecraft.world.phys.shapes.CollisionContext.empty());
                    var full=net.minecraft.world.phys.shapes.Shapes.block();
                    var xor=net.minecraft.world.phys.shapes.BooleanOp.NOT_SAME;
                    if(net.minecraft.world.phys.shapes.Shapes.joinIsNotEmpty(collision,full,xor) ||
                       net.minecraft.world.phys.shapes.Shapes.joinIsNotEmpty(outline,full,xor)) {
                        throw new IllegalStateException("non-cube without shape fixture: "+s);
                    }
                }
                int id=Block.getId(s);
                System.out.printf(Locale.ROOT,"MC_MODEL_STATE %d %s %s%n",id,block,selector.isEmpty()?"-":selector);
                var entry=variants.get(block).get(selector);
                var choices=entry.isJsonArray()?entry.getAsJsonArray().asList():List.of(entry);
                for (int choice=0;choice<choices.size();choice++) for (var face : bake(jar, choices.get(choice).getAsJsonObject(), mat)) {
                    var q=face.quad();
                    var r=new StringBuilder("MC_QUAD ").append(id).append(" ").append(choice).append(" ").append(q.direction().get3DDataValue()).append(" ").append(face.texture());
                    for (int i=0;i<4;i++) {
                        var p=q.position(i); long uv=q.packedUV(i);
                        for (float v : new float[]{p.x(),p.y(),p.z(),UVPair.unpackU(uv),UVPair.unpackV(uv)})
                            r.append(" ").append(Math.round(v*100000));
                    }
                    System.out.println(r);
                }
            }
        }
    }
}

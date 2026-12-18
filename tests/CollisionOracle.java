// Run with JDK 25; classpath is the original 26.4.1 client JAR plus its launcher libraries.
import java.util.Set;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.EmptyBlockGetter;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.shapes.BooleanOp;
import net.minecraft.world.phys.shapes.Shapes;

class CollisionOracle {
    static final Set<String> SPRUCE = Set.of("spruce_slab","spruce_stairs");
    static final Set<String> BLOCKS = Set.of("air", "cave_air", "void_air", "water", "stone", "oak_slab", "oak_stairs");

    public static void main(String[] args) {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        for (var state : Block.BLOCK_STATE_REGISTRY) {
            var name = BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString();
            if (!name.startsWith("minecraft:") || !(args.length>0&&args[0].equals("spruce") ? SPRUCE : BLOCKS).contains(name.substring(10))) continue;
            var shape = state.getCollisionShape(EmptyBlockGetter.INSTANCE, BlockPos.ZERO);
            int id = Block.getId(state);
            // Print one result per line; the launcher logger prepends its own header.
            var out = new StringBuilder("MC_SHAPE ").append(id).append(" ").append(name.substring(10));
            for (AABB box : shape.toAabbs()) {
                for (double v : new double[]{box.minX, box.minY, box.minZ, box.maxX, box.maxY, box.maxZ}) out.append(' ').append(v);
            }
            System.out.println(out);
            for (double x : new double[]{0.125, 0.875})
            for (double z : new double[]{0.125, 0.875})
            for (double feet : new double[]{0.125, 0.375, 0.5, 0.625, 0.875, 1.0, 1.125}) {
                var player = new AABB(x-0.3, feet, z-0.3, x+0.3, feet+1.8, z+0.3);
                boolean hit = Shapes.joinIsNotEmpty(shape, Shapes.create(player), BooleanOp.AND);
                System.out.printf(java.util.Locale.ROOT, "MC_HIT %d %.3f %.3f %.3f %d%n", id, x, feet, z, hit ? 1 : 0);
            }
        }
    }
}

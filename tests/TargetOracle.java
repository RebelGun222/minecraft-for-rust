// Java 26.4.1 client + launcher dependency jars on the classpath.
import java.util.Set;
import net.minecraft.SharedConstants;
import net.minecraft.server.Bootstrap;
import net.minecraft.core.BlockPos;
import net.minecraft.core.registries.BuiltInRegistries;
import net.minecraft.world.level.BlockGetter;
import net.minecraft.world.level.ClipContext;
import net.minecraft.world.level.block.Block;
import net.minecraft.world.level.block.Blocks;
import net.minecraft.world.level.block.entity.BlockEntity;
import net.minecraft.world.level.block.state.BlockState;
import net.minecraft.world.level.material.FluidState;
import net.minecraft.world.phys.AABB;
import net.minecraft.world.phys.HitResult;
import net.minecraft.world.phys.Vec3;
import net.minecraft.world.phys.shapes.CollisionContext;

class TargetOracle {
    static final Set<String> SPRUCE = Set.of("spruce_slab","spruce_stairs");
    static final Set<String> BLOCKS = Set.of("air", "cave_air", "void_air", "water", "stone", "oak_slab", "oak_stairs");
    static final BlockPos BACK = new BlockPos(0, 0, 1);
    record FakeWorld(BlockState front, boolean withBack) implements BlockGetter {
        public BlockState getBlockState(BlockPos p) {
            if (p.equals(BlockPos.ZERO)) return front;
            if (withBack && p.equals(BACK)) return Blocks.STONE.defaultBlockState();
            return Blocks.AIR.defaultBlockState();
        }
        public FluidState getFluidState(BlockPos p) { return getBlockState(p).getFluidState(); }
        public BlockEntity getBlockEntity(BlockPos p) { return null; }
        public int getHeight() { return 384; }
        public int getMinY() { return -64; }
    }

    static final double[][] RAYS = {
        { .25,.25,-2, .25,.25,3 }, { .25,.75,-2, .25,.75,3 },
        { .75,.25,-2, .75,.25,3 }, { .75,.75,-2, .75,.75,3 },
        { 3,.75,.75, -1,.75,.75 }, { -2,.25,.25, 2,.25,.25 },
        { .25,3,.75, .25,-1,.75 }, { .75,-2,.25, .75,2,.25 },
        { -.5,1.25,-2, 1.25,.25,2 }, { .25,.25,.25, .25,.25,2 },
        { .25,.25,-2, .25,.25,-.25 }, { .5,.875,.75, .5,.875,-1 },
    };
    public static void main(String[] args) {
        SharedConstants.tryDetectVersion();
        Bootstrap.bootStrap();
        for (var state : Block.BLOCK_STATE_REGISTRY) {
            var name = BuiltInRegistries.BLOCK.getKey(state.getBlock()).toString();
            if (!name.startsWith("minecraft:") || !(args.length>0&&args[0].equals("spruce") ? SPRUCE : BLOCKS).contains(name.substring(10))) continue;
            int id = Block.getId(state);
            var noBack = new FakeWorld(state, false);
            var shape = state.getShape(noBack, BlockPos.ZERO, CollisionContext.empty());
            var boxes = new StringBuilder("MC_OUTLINE ").append(id).append(" ").append(name.substring(10));
            for (AABB b : shape.toAabbs()) {
                for (double v : new double[]{b.minX, b.minY, b.minZ, b.maxX, b.maxY, b.maxZ}) boxes.append(' ').append(v);
            }
            System.out.println(boxes);
            for (int i = 0; i < RAYS.length; i++) {
                var a = RAYS[i];
                boolean back = i < 4;
                var hit = new FakeWorld(state, back).clip(new ClipContext(
                    new Vec3(a[0],a[1],a[2]), new Vec3(a[3],a[4],a[5]), ClipContext.Block.OUTLINE,
                    ClipContext.Fluid.NONE, CollisionContext.empty()));
                var row = new StringBuilder("MC_TARGET ").append(id).append(" ").append(back ? 1 : 0);
                for (double v : a) row.append(' ').append(v);
                if (hit.getType() == HitResult.Type.MISS) row.append(" -1");
                else {
                    var p = hit.getBlockPos();
                    var v = hit.getLocation();
                    row.append(' ').append(hit.getDirection().get3DDataValue())
                       .append(' ').append(p.getX()).append(' ').append(p.getY()).append(' ').append(p.getZ())
                       .append(' ').append(v.x).append(' ').append(v.y).append(' ').append(v.z);
                }
                System.out.println(row);
            }
        }
    }
}

// Runs all independent oracle sections in a single bootstrap of the original JVM.
class PortOracle {
    public static void main(String[] args) throws Exception {
        System.out.println("MC_SUITE position");
        Parity.main(args);
        System.out.println("MC_SUITE collision");
        CollisionOracle.main(new String[0]);
        System.out.println("MC_SUITE targeting");
        TargetOracle.main(new String[0]);
        System.out.println("MC_SUITE spruce_collision");
        CollisionOracle.main(new String[]{"spruce"});
        System.out.println("MC_SUITE spruce_targeting");
        TargetOracle.main(new String[]{"spruce"});
        System.out.println("MC_SUITE models");
        ModelOracle.main(args);
        System.out.println("MC_SUITE weighted");
        WeightedOracle.main(args);
        System.out.println("MC_SUITE done");
    }
}

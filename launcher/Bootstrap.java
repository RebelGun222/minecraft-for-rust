package rustclient;
import java.nio.file.*;
import java.util.*;
import javax.swing.JOptionPane;

public final class Bootstrap {
    public static void main(String[] args) {
        try {
            Path dir = Path.of(Bootstrap.class.getProtectionDomain().getCodeSource().getLocation().toURI()).getParent();
            Path jar = dir.resolveSibling("26.4.1").resolve("26.4.1.jar");
            Path exe = dir.resolve("minecraft-rust.exe");
            if (!Files.isRegularFile(exe) || !Files.isRegularFile(jar))
                throw new Exception("Missing minecraft-rust.exe or 26.4.1.jar");
            if (Arrays.asList(args).contains("--verify-rust")) {
                if (new ProcessBuilder(exe.toString(),"--help").inheritIO().start().waitFor()!=0) throw new Exception("EXE smoke test failed");
                return;
            }
            List<String> cmd = new ArrayList<>();
            cmd.add(exe.toString());
            Path cfg = dir.resolve("server.txt");
            if (Files.exists(cfg)) {
                String[] fields = Files.readString(cfg).strip().split("\\s+");
                if(fields.length!=3) throw new Exception("server.txt: HOST PORT NAME");
                cmd.add("live");
                cmd.addAll(Arrays.asList(fields));
            } else if(Arrays.asList(args).contains("--verify-render")) cmd.add("--screenshot");
            else {
                String line=JOptionPane.showInputDialog(null,"Server, port, nickname", "localhost 25565 Steve");
                if(line==null)return;
                String[] fields=line.strip().split("\\s+");
                if(fields.length!=3)throw new Exception("HOST PORT NAME");
                cmd.add("live");
                cmd.addAll(Arrays.asList(fields));
            }
            ProcessBuilder pb = new ProcessBuilder(cmd).directory(dir.toFile()).redirectErrorStream(true)
                .redirectOutput(dir.resolve("rust.log").toFile());
            pb.environment().put("MC_JAR",jar.toString());
            if(pb.start().waitFor()!=0) throw new Exception("See " + dir.resolve("rust.log"));
        } catch(Exception e) {
            System.err.println(e);
            if(!java.awt.GraphicsEnvironment.isHeadless()) JOptionPane.showMessageDialog(null,e.getMessage(),"Minecraft Rust",JOptionPane.ERROR_MESSAGE);
            System.exit(1);
        }
    }
}

import java.io.*;
import java.net.*;
import java.nio.charset.StandardCharsets;
import java.security.*;
import java.security.spec.X509EncodedKeySpec;
import java.util.Arrays;
import java.util.concurrent.TimeUnit;
import java.util.zip.*;
import javax.crypto.*;
import net.minecraft.util.crypto.*;

// A scripted loopback peer, using the unmodified 26.4.1 crypto classes.
public class Peer {
    DataInputStream in;
    OutputStream out;
    boolean compressed;
    static final long SALT = -319845123456789L;

    static void check(boolean ok) {
        if (!ok) throw new AssertionError("Unexpected client data");
    }

    static int var(DataInputStream s) throws IOException {
        int n = 0;
        for (int shift = 0; shift <= 28; shift += 7) {
            int b = s.readUnsignedByte();
            n |= (b & 127) << shift;
            if (b < 128) return n;
        }
        throw new IOException("invalid varint");
    }

    static byte[] v(int n) {
        var b = new ByteArrayOutputStream();
        while (n >= 128) {
            b.write(n | 128);
            n >>>= 7;
        }
        b.write(n);
        return b.toByteArray();
    }

    static byte[] cat(Object... parts) throws IOException {
        var buf = new ByteArrayOutputStream();
        var data = new DataOutputStream(buf);
        for (Object p : parts) {
            if (p instanceof Integer i) data.writeByte(i);
            else if (p instanceof Long l) data.writeLong(l);
            else if (p instanceof String text) {
                byte[] utf = text.getBytes(StandardCharsets.UTF_8);
                data.write(v(utf.length));
                data.write(utf);
            } else data.write((byte[])p);
        }
        return buf.toByteArray();
    }

    void send(Object... parts) throws IOException {
        byte[] raw = cat(parts);
        if (compressed && raw.length >= 8) {
            var buf = new ByteArrayOutputStream();
            buf.write(v(raw.length));
            try (var deflater = new DeflaterOutputStream(buf)) { deflater.write(raw); }
            raw = buf.toByteArray();
        } else if (compressed) raw = cat(0, raw);
        out.write(v(raw.length));
        out.write(raw);
        out.flush();
    }

    byte[] recv() throws IOException {
        int n = var(in);
        check(n > 0 && n < 4096);
        byte[] data = new byte[n];
        in.readFully(data);
        if (!compressed) return data;
        var body = new DataInputStream(new ByteArrayInputStream(data));
        int size = var(body);
        if (size == 0) return body.readAllBytes();
        byte[] plain = new InflaterInputStream(body).readNBytes(4096);
        check(plain.length == size);
        return plain;
    }

    void expect(Object... parts) throws IOException {
        check(Arrays.equals(recv(), cat(parts)));
    }

    void exchange() throws Exception {
        var pair = KeyPairGenerator.getInstance("X25519").generateKeyPair();
        var handshake = new SessionKeyExchange(new SessionCommonInfo(779, SALT, false),
            SessionKeyExchange.DEFAULT_SERVER_SIDE, "local", pair);
        var key = pair.getPublic().getEncoded();
        send(1, SALT, "local", v(key.length), key, 0);
        var reply = recv();
        check(reply.length == 78 && reply[0] == 1 && reply[1] == 44);
        var pub = KeyFactory.getInstance("XDH").generatePublic(
            new X509EncodedKeySpec(Arrays.copyOfRange(reply, 2, 46)));
        var keys = handshake.createSessionKeys(new PublicPeerInfo(pub, "Steve"));
        var signature = keys.computeIntegrityDigest();
        check(MessageDigest.isEqual(Arrays.copyOfRange(reply, 46, 78), signature));
        var iv = new StreamCryptoUtils.IVGenerator(signature).generatePair();
        send(6, 1);
        expect(5);
        var enc = Cipher.getInstance("AES/CFB8/NoPadding");
        enc.init(Cipher.ENCRYPT_MODE, keys.streamAToB(), iv.serverToClient());
        var dec = Cipher.getInstance("AES/CFB8/NoPadding");
        dec.init(Cipher.DECRYPT_MODE, keys.streamBToA(), iv.clientToServer());
        in = new DataInputStream(new CipherInputStream(in, dec));
        out = new CipherOutputStream(out, enc);
    }

    void test(String exe, boolean crypto, boolean live) throws Exception {
        try (var listener = new ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))) {
            listener.setSoTimeout(15000);
            int port = listener.getLocalPort();
            var app = new ProcessBuilder(exe, live ? "live" : "join", "127.0.0.1", Integer.toString(port), "Steve")
                .redirectError(ProcessBuilder.Redirect.INHERIT).start();
            try (var socket = listener.accept()) {
                socket.setSoTimeout(15000);
                socket.setTcpNoDelay(true);
                in = new DataInputStream(socket.getInputStream());
                out = socket.getOutputStream();
                expect(0, v(779), "127.0.0.1", port >> 8, port, 2);
                var hello = recv();
                check(hello.length == 23 && hello[0] == 0);
                byte[] profile = cat(Arrays.copyOfRange(hello, 7, 23), "Steve");
                if (crypto) exchange();
                send(4, v(256), "test:probe", 1, 2);
                expect(2, v(256), 0);
                send(5, "test:cookie");
                expect(4, "test:cookie", 0);
                send(3, 8);
                send(2, profile, 0, new byte[16], 2);
                expect(3);
                compressed = true;
                expect(2, "minecraft:brand", "minecraft-rust");
                expect(0, "ru_ru", 4, 0, 1, 127, 1, 0, 0, 0);
                send(15, 0);
                expect(7, 0);
                send(7, "minecraft:worldgen/biome", 0);
                send(4, SALT);
                expect(4, SALT);
                send(5, 1, 2, 3, 4);
                expect(5, 1, 2, 3, 4);
                send(3);
                expect(3);
                send(51, 0,0,0,42, 0,1,"minecraft:overworld",10,4,4,0,1,0,
                     0,"minecraft:overworld",0,0,0,0,0,63,0,0);
                long x = Double.doubleToLongBits(24.25);
                send(74, v(300), x, new byte[52]);
                expect(0, v(300), x, new byte[24]);
                send(74, v(301), x, new byte[51], 1);
                expect(0, v(301), Double.doubleToLongBits(48.5), new byte[24]);
                send(46, SALT);
                expect(28, SALT);
                send(13);
                var sections = new ByteArrayOutputStream();
                for (int i = 0; i < 24; i++) sections.write(cat(0,0,0,0,0,0,0,1));
                send(47, live ? 0x0000000300000000L : 0xfffffffe00000003L, 0, v(sections.size()), sections.toByteArray(),
                     0,0,0,0,0,0,0);
                send(12, 1);
                if(live){
                    expect(44);
                    send(9, (48L<<38)|(2L<<12)|4095L, 1);
                    send(1, 23, new byte[16], v(161), Double.doubleToLongBits(50), 0L, Double.doubleToLongBits(4),new byte[5]);
                    send(55,23,1,16,0,0,0,0,0);
                    send(46, SALT+1);
                    boolean moved=false, batch=false, pong=false;
                    for(int i=0;i<100 && !(moved&&batch&&pong);i++){
                        byte[] packet=recv();
                        switch(packet[0]){
                            case 31 -> { check(packet.length==34); moved=true; }
                            case 11 -> batch=true;
                            case 28 -> {check(Arrays.equals(packet,cat(28,SALT+1)));pong=true;}
                            case 13 -> {}
                            default -> throw new AssertionError("packet "+packet[0]);
                        }
                    }
                    check(moved&&batch&&pong);
                    send(79,1,23);
                    send(39,3L);
                    send(46, SALT+2);
                    for(int i=0;i<100;i++){
                        if(Arrays.equals(recv(),cat(28,SALT+2))){
                            System.out.println("LIVE: movement, chunk batch and both keepalives OK");
                            return;
                        }
                    }
                    throw new AssertionError("lost connection");
                }
                expect(11, 64,128,0,0);
                check(app.waitFor(10, TimeUnit.SECONDS));
                String result = new String(app.getInputStream().readAllBytes(), StandardCharsets.UTF_8);
                System.out.print(result);
                check(app.exitValue() == 0 && result.contains("Chunk (-2, 3) / 24 sections / 98304 blocks"));
                check(result.contains("encrypted=" + crypto));
            } finally { app.destroyForcibly(); }
        }
    }

    public static void main(String[] args) throws Exception {
        new Peer().test(args[0], false,false);
        new Peer().test(args[0], true,false);
        new Peer().test(args[0], true,true);
    }
}

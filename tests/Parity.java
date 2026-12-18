import java.lang.classfile.*;
import java.lang.constant.ClassDesc;
import java.util.jar.*;
import java.util.*;
import java.lang.reflect.*;

// Copy only self-contained static methods into an in-memory class with
// the same binary name. No changes to method bytecode or constants.
public class Parity extends ClassLoader {
    final JarFile jar;
    Parity(String path) throws Exception {jar=new JarFile(path);}
    Class<?> isolate(String path,String... keep)throws Exception{
        var cf=ClassFile.of();
        var source=cf.parse(jar.getInputStream(jar.getJarEntry(path+".class")).readAllBytes());
        var methods=Set.of(keep);
        var bytes=cf.build(ClassDesc.of(path.replace('/','.')), b->{
            for(var m:source.methods()) if(methods.contains(m.methodName().stringValue()+m.methodType().stringValue()))b.with(m);
        });
        return defineClass(null,bytes,0,bytes.length);
    }
    static Object call(Class<?> c,String name,Object... args)throws Exception{
        for(Method m:c.getDeclaredMethods())if(m.getName().equals(name)){
            m.setAccessible(true);return m.invoke(null,args);
        }
        throw new AssertionError(name);
    }
    public static void main(String[] args)throws Exception{
        Parity p=new Parity(args[0]);
        Class<?> v=p.isolate("net/minecraft/network/protocol/game/VecDeltaCodec","encode(D)J","decode(J)D","encodingPrecisionLoss(D)D","isDeltaTooBig(JJJ)Z");
        Class<?> s=p.isolate("net/minecraft/core/SectionPos","asLong(III)J","x(J)I","y(J)I","z(J)I","sectionRelativeX(S)I","sectionRelativeY(S)I","sectionRelativeZ(S)I");
        Class<?> c=p.isolate("net/minecraft/world/level/ChunkPos","pack(II)J","getX(J)I","getZ(J)I");
        Class<?> cache=p.isolate("net/minecraft/client/multiplayer/ClientChunkCache","calculateStorageRange(I)I");
        var rng=new Random(779);
        for(int i=0;i<4096;i++){
            int x=rng.nextInt(),y=rng.nextInt(),z=rng.nextInt();
            short q=(short)i;
            long a=(long)call(s,"asLong",x,y,z), b=(long)call(c,"pack",x,z);
            double f=i%2==0?(i-2048.5)/4096.0:rng.nextDouble()*60000000-30000000;
            long t=i%4==0?32767:i%4==1?-32768:i%4==2?32768:-32769;
            System.out.println(String.join(" ",Arrays.asList(x,y,z,i,a,call(s,"x",a),call(s,"y",a),call(s,"z",a),
                call(s,"sectionRelativeX",q),call(s,"sectionRelativeY",q),call(s,"sectionRelativeZ",q),
                b,call(c,"getX",b),call(c,"getZ",b),Double.doubleToLongBits(f),
                call(v,"encode",f),Double.doubleToLongBits((double)call(v,"encodingPrecisionLoss",f)),
                t,call(v,"isDeltaTooBig",t,0L,0L).equals(true)?1:0,call(cache,"calculateStorageRange",i%33))
                .stream().map(Object::toString).toList()));
        }
    }
}

package io.opencore.voxelpreview;

import java.util.ArrayList;
import java.util.Arrays;
import java.util.List;

/** UI-only bounded framing/ordered key check. Native registry/codec/pose/budget remain authoritative. */
final class WindowPlan {
    static final int MAX_COORD=1_875_000,MAX_RADIUS=3,DEFAULT_RADIUS=1,MAX_SECTIONS=49;
    static final int MCS2_BYTES=8248,MCC1_MIN=60,MCC1_MAX=8252,MAX_BATCH_BYTES=MAX_SECTIONS*MCC1_MAX;
    enum Format { MCS2,MCC1 }
    static final class Key {
        final int x,z;
        Key(int x,int z){this.x=x;this.z=z;}
        @Override public boolean equals(Object o){return o instanceof Key&&((Key)o).x==x&&((Key)o).z==z;}
        @Override public int hashCode(){return x*31+z;}
    }
    static final class Window {
        final int x,z,layer,radius,sections;
        private Window(int x,int z,int layer,int radius){this.x=x;this.z=z;this.layer=layer;this.radius=radius;sections=(2*radius+1)*(2*radius+1);}
        static Window checked(int x,int z,int layer,int radius){
            if(radius<0||radius>MAX_RADIUS||layer< -MAX_COORD||layer>MAX_COORD)return null;
            int bound=MAX_COORD-radius;
            return x< -bound||x>bound||z< -bound||z>bound?null:new Window(x,z,layer,radius);
        }
        boolean contains(Key k){return k!=null&&k.x>=x-radius&&k.x<=x+radius&&k.z>=z-radius&&k.z<=z+radius;}
        @Override public boolean equals(Object o){return o instanceof Window&&((Window)o).x==x&&((Window)o).z==z&&((Window)o).layer==layer&&((Window)o).radius==radius;}
        @Override public int hashCode(){return ((x*31+z)*31+layer)*31+radius;}
    }
    static Key[] required(Window base,Window target){
        if(target==null||base!=null&&(base.layer!=target.layer||base.radius!=target.radius))return null;
        List<Key> out=new ArrayList<>(target.sections);
        for(int x=target.x-target.radius;x<=target.x+target.radius;x++)for(int z=target.z-target.radius;z<=target.z+target.radius;z++){
            Key k=new Key(x,z);if(base==null||!base.contains(k))out.add(k);
        }
        return out.toArray(new Key[0]);
    }
    /** Optional worker handoff for bounded user-authorized/fixture source. Name deliberately
     * 'bounded', not 'validated': frame CRC/origin/registry/content not trusted until Rust. */
    static final class Batch {
        final Window base,target;final Format format;final int bytes;
        private final Key[] keys;private final byte[][] payload;
        private Batch(Window base,Window target,Format format,Key[] keys,byte[][] payload,int bytes){this.base=base;this.target=target;this.format=format;this.keys=keys;this.payload=payload;this.bytes=bytes;}
        int count(){return keys.length;}
        int[] copyPackedKeys(){int[] out=new int[keys.length*2];for(int i=0;i<keys.length;i++){out[i*2]=keys[i].x;out[i*2+1]=keys[i].z;}return out;}
        byte[][] copyPayloadForSynchronousNative(){byte[][] out=new byte[payload.length][];for(int i=0;i<out.length;i++)out[i]=payload[i].clone();return out;}
    }
    /** Single complete exact-order incoming set; no missing, duplicates, implicit air, or extra keys. */
    static Batch bounded(Window base,Window target,Format format,Key[] keys,byte[][] payload){
        if(format==null||keys==null||payload==null||keys.length>MAX_SECTIONS||keys.length!=payload.length)return null;
        Key[] expected=required(base,target);if(expected==null||!Arrays.equals(expected,keys.clone()))return null;
        byte[][] local=payload.clone(); // freeze references before bounded length check/copy
        int total=0;
        for(byte[] b:local){
            if(b==null||(format==Format.MCS2?b.length!=MCS2_BYTES:b.length<MCC1_MIN||b.length>MCC1_MAX))return null;
            total+=b.length;if(total>MAX_BATCH_BYTES)return null;
        }
        byte[][] immutable=new byte[local.length][];
        for(int i=0;i<immutable.length;i++)immutable[i]=local[i].clone();
        return new Batch(base,target,format,expected,immutable,total);
    }
}

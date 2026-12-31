package io.opencore.voxelpreview;

import java.util.concurrent.atomic.AtomicLong;

/** Original six opaque material IDs, UI colors, and generation gate for confirmed native selection. */
final class CreativeMaterials {
    static final int DEFAULT=1, FIRST=1, LAST=6, TYPED_LAST=7;
    private static final String[] LABEL={"","草地","泥土","石材","沙色","木材","叶片","琥珀瓦"};
    // Round the existing original base RGB palette to nearest 8-bit channel.
    private static final int[] RGB={0,0x59a647,0x7a4a29,0x7a828a,0xd6c27d,0x87572e,0x307a40,0xe68d2f};
    private CreativeMaterials(){}
    static boolean valid(int id){return valid(id,false);}
    static boolean valid(int id,boolean typed){return id>=FIRST&&id<=(typed?TYPED_LAST:LAST);}
    static int confirmed(int getter){return confirmed(getter,false);}
    static int confirmed(int getter,boolean typed){return valid(getter,typed)?getter:0;}
    static boolean selectionConfirmed(int desired,boolean setter,int getter){return selectionConfirmed(desired,setter,getter,false);}
    static boolean selectionConfirmed(int desired,boolean setter,int getter,boolean typed){
        return valid(desired,typed)&&setter&&desired==getter;
    }
    static String label(int id){return label(id,false);}
    static String label(int id,boolean typed){return valid(id,typed)?LABEL[id]:"未确认";}
    static int rgb(int id){return rgb(id,false);}
    static int rgb(int id,boolean typed){return valid(id,typed)?RGB[id]:0;}
    static boolean darkText(int id){return darkText(id,false);}
    static boolean darkText(int id,boolean typed){
        int rgb=rgb(id,typed);
        int r=(rgb>>16)&255,g=(rgb>>8)&255,b=rgb&255;
        return r*299+g*587+b*114>=126000;
    }

    /** Shared epoch between main and GL threads. Invalidation or selection makes earlier reports stale. */
    static final class Gate {
        private final AtomicLong epoch=new AtomicLong();
        private final AtomicLong sync=new AtomicLong();
        long requestSync(){
            long token=epoch.incrementAndGet();
            // A concurrently issued, newer token must not be replaced by an older sync request.
            for(;;){
                long old=sync.get();if(old>=token)break;
                if(sync.compareAndSet(old,token))break;
            }
            return token;
        }
        long selection(){return epoch.incrementAndGet();}
        boolean current(long token){return token>0&&epoch.get()==token;}
        long pollSync(){
            long token=sync.get();
            if(token==0||!sync.compareAndSet(token,0))return 0;
            return current(token)?token:0;
        }
    }
}

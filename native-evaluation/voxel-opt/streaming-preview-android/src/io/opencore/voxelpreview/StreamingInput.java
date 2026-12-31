package io.opencore.voxelpreview;

/** Input-only read-only walk/look; no jump, place, remove, inventory or other action bits. */
final class StreamingInput {
    static final int LEFT=1,RIGHT=2,FORWARD=4,BACK=8;
    private int moves;private float dx,dy;
    synchronized void hold(int mask,boolean on){if((mask&~15)!=0)return;if(on)moves|=mask;else moves&=~mask;}
    synchronized void look(float right,float down){
        if(Float.isFinite(right)&&Float.isFinite(down)){
            dx=Math.max(-1.5f,Math.min(1.5f,dx+right));dy=Math.max(-1.5f,Math.min(1.5f,dy+down));
        }
    }
    synchronized void consume(float[] out){
        float strafe=((moves&RIGHT)!=0?1:0)-((moves&LEFT)!=0?1:0);
        float forward=((moves&FORWARD)!=0?1:0)-((moves&BACK)!=0?1:0);
        if(strafe!=0&&forward!=0){strafe*=0.70710677f;forward*=0.70710677f;}
        out[0]=strafe;out[1]=forward;out[2]=dx;out[3]=dy;dx=dy=0;
    }
    synchronized void clear(){moves=0;dx=dy=0;}
}

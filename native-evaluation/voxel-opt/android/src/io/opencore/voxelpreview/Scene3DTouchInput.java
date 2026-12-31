// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

/** Bounded pointer-ID touch input adapter. No event list, timers or native
 * functions. Activity clears on pause/stop; exact current ticker gates. */
final class Scene3DTouchInput {
    static final int FORWARD=0,LEFT=1,RIGHT=2,BACK=3;
    interface Sink {void move(float strafe,float forward);void look(float yaw,float pitch);void jump();}
    private final Sink sink;private final int[] pointers={-1,-1,-1,-1};private int viewPointer=-1;private float lastX,lastY;private boolean active;
    Scene3DTouchInput(Sink sink){if(sink==null)throw new IllegalArgumentException();this.sink=sink;}
    void active(boolean next){if(active==next)return;if(active){clear();active=false;}else{active=true;clear();}}
    void clear(){java.util.Arrays.fill(pointers,-1);viewPointer=-1;lastX=lastY=0;if(active)sink.move(0,0);}
    private void emit(){if(active)sink.move((pointers[RIGHT]>=0?1:0)-(pointers[LEFT]>=0?1:0),(pointers[FORWARD]>=0?1:0)-(pointers[BACK]>=0?1:0));}
    boolean down(int direction,int pointer){if(!active||direction<0||direction>=4||pointer<0||pointers[direction]>=0)return false;
        for(int p:pointers)if(p==pointer)return false;if(viewPointer==pointer)return false;pointers[direction]=pointer;emit();return true;}
    boolean up(int direction,int pointer){if(direction<0||direction>=4||pointer<0||pointers[direction]!=pointer)return false;pointers[direction]=-1;emit();return true;}
    void cancel(int direction){if(direction>=0&&direction<4&&pointers[direction]>=0){pointers[direction]=-1;emit();}}
    int heldPointer(int direction){return direction>=0&&direction<4?pointers[direction]:-1;}
    int viewPointer(){return viewPointer;}
    boolean engaged(){if(viewPointer>=0)return true;for(int p:pointers)if(p>=0)return true;return false;}
    boolean beginLook(int pointer,float x,float y){if(!active||pointer<0||viewPointer!=-1||!Float.isFinite(x)||!Float.isFinite(y))return false;for(int p:pointers)if(p==pointer)return false;viewPointer=pointer;lastX=x;lastY=y;return true;}
    boolean drag(int pointer,float x,float y,int width,int height){if(!active||pointer!=viewPointer||pointer<0||!Float.isFinite(x)||!Float.isFinite(y)||width<1||height<1)return false;
        double dx=(double)x-lastX,dy=(double)y-lastY;lastX=x;lastY=y;float yaw=(float)Math.max(-.5,Math.min(.5,dx*2.4/width));float pitch=(float)Math.max(-.5,Math.min(.5,-dy*1.8/height));if(yaw!=0||pitch!=0)sink.look(yaw,pitch);return true;}
    boolean endLook(int pointer){if(pointer<0||viewPointer!=pointer)return false;viewPointer=-1;return true;}
    void cancelLook(){viewPointer=-1;}
    boolean jump(){if(!active)return false;sink.jump();return true;}
}

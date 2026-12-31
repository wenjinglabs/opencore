package io.opencore.voxelpreview;

import static io.opencore.voxelpreview.OriginalScene3DPreview.*;

/** Exact frozen host fixture JNI signatures. No new symbols, no screen transfer. */
final class Scene3DJniAdapter implements Scene3DRoute.Native {
    public long open(Scene3DRoute.OpenSpec o){return nativeSceneOpen(o.seed,o.x,o.layer,o.z,o.fx,o.fy,o.fz,o.profile);}
    public int create(long s,long g,int w,int h){return nativeSceneRendererCreate(s,g,w,h);}
    public long command(long s,long g,Scene3DInfo before,Scene3DRoute.Action a){
        long rev=before.revision(),ticket=before.ticket();
        switch(a.kind){
            case STEP:return nativeSceneControl(s,g,rev,0,a.a,a.b,a.c,0,0);
            case LOOK:return nativeSceneControl(s,g,rev,1,0,0,0,a.a,a.b);
            case JUMP:return nativeSceneControl(s,g,rev,2,a.a,a.b,a.c,0,0);
            case SHIFT:return nativeSceneBeginShift(s,g,rev,a.x,a.y,a.z);
            case TELEPORT:return nativeSceneBeginTeleport(s,g,rev,a.x,a.y,a.z,a.a,a.b,a.c);
            case STAGE:return nativeSceneStage(s,g,ticket);
            case COMMIT:return nativeSceneCommit(s,g,ticket);
            case CANCEL:return nativeSceneCancel(s,g,ticket);
            case TELEPORT_CURRENT:return nativeSceneTeleportCurrent(s,g,rev,a.a,a.b,a.c);
            case DRAW:return nativeSceneDraw(s,g,rev);
            case RESET:return nativeSceneReset(s,g);
            case COPY_CREATE:return nativeSceneCopyTargetCreate(s,g,before.width(),before.height(),a.budget);
            case COPY:return nativeSceneCopyCurrent(s,g,rev,before.frontSequence(),before.targetSerial());
            case COPY_CLOSE:return nativeSceneCopyTargetClose(s,g,before.targetSerial());
            default:throw new AssertionError("unhandled exact offscreen command");
        }
    }
    public int release(long s,long g){return nativeSceneRelease(s,g);}
    public int knownLost(long s,long g){return nativeSceneContextLost(s,g);}
    public int close(long s,long rev){return nativeSceneClose(s,rev);}
    public long[] info(long s){return nativeSceneInfo(s);}
}

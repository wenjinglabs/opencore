package io.opencore.voxelpreview;
import static io.opencore.voxelpreview.StreamingNativeContract.*;
import static io.opencore.voxelpreview.StreamingPreviewActivity.*;
import static io.opencore.voxelpreview.StreamingHostEgl.*;

/** Actual production-shaped route/controller+GLES JNI, host EGL pbuffer only. */
final class StreamingRouteJniTest {
    static int checks;
    static void check(boolean b,String reason){if(!b)throw new AssertionError("check "+checks+": "+reason);checks++;}
    static final class Real implements Api {
        int queries,frames,moves,abandons,releases,creates,closes;
        Runnable beforeMove;
        public long open(int seed,int x,int z){return nativeStreamingOpen(seed,x,z);}
        public int rendererCreate(long s,long g){creates++;return nativeStreamingRendererCreate(s,g);}
        public int frame(long s,long g,float dt,float x,float z,float yaw,float pitch,int w,int h){frames++;return nativeStreamingFrame(s,g,dt,x,z,yaw,pitch,w,h);}
        public int move(long s,long g,int x,int z,int mode){moves++;if(beforeMove!=null){Runnable r=beforeMove;beforeMove=null;r.run();}return nativeStreamingMove(s,g,x,z,mode);}
        public long[] info(long s){queries++;return nativeStreamingInfo(s);}
        public int release(long s,long g){releases++;return nativeStreamingRelease(s,g);}
        public int abandon(long s,long g){abandons++;return nativeStreamingAbandon(s,g);}
        public int close(long s){closes++;return nativeStreamingClose(s);}
    }
    static void pose(Info a,Info b){check(Double.doubleToRawLongBits(a.positionX)==Double.doubleToRawLongBits(b.positionX)&&Double.doubleToRawLongBits(a.positionY)==Double.doubleToRawLongBits(b.positionY)&&Double.doubleToRawLongBits(a.positionZ)==Double.doubleToRawLongBits(b.positionZ)&&Float.floatToRawIntBits(a.yaw)==Float.floatToRawIntBits(b.yaw)&&Float.floatToRawIntBits(a.pitch)==Float.floatToRawIntBits(b.pitch),"exact pose");}
    static void draw(StreamingRoute r,StreamingRoute.Context c,boolean sample){check(r.frame(c,0,0,0,0,0,sample)==OK,"JNI EGL draw err "+r.error());}
    static void ready(StreamingRoute r,StreamingRoute.Context c){check(c!=null&&c.ready,"renderer confirmed err "+r.error());check(r.resize(c,160,120),"resize");r.foreground(true);check(!r.canWalk(c),"first frame required");draw(r,c,true);check(r.canWalk(c)&&r.info().frameValid&&nonSky()>0,"visible real scene");}
    public static void main(String[] args){
        Real nativeApi=new Real();StreamingRoute r=new StreamingRoute(nativeApi);
        check(r.openWorker()==OK,"real open "+r.error());long sid=r.session();Info init=r.info();check(init!=null&&init.revision==1&&init.x==-1&&init.z==-1&&!init.frameValid,"initial info");
        check(create(0),"EGL create0");StreamingRoute.Context c=r.attachContext();ready(r,c);long digest=pixelDigest();
        int q=nativeApi.queries;for(int i=0;i<30;i++)draw(r,c,false);check(nativeApi.queries==q,"no idle extra JNI info");draw(r,c,true);check(r.info().hits==9&&r.info().uploadBytes==0&&pixelDigest()==digest,"stable cache exact");
        // Move after unsampled walking: route must query actual current controller pose, not stale UI sample.
        draw(r,c,false);check(r.frame(c,.05f,0,1,0,0,false)==OK,"real movement");Info before=checked(nativeStreamingInfo(sid),sid);
        Info snapshot=r.diagnosticSnapshot(c);check(snapshot!=null&&snapshot.frames==before.frames&&snapshot.frameValid,"fresh actual diagnostic");pose(before,snapshot);
        String report=StreamingSnapshot.json(snapshot,"0.17.0",30);check(report!=null&&report.contains("\"session_completed_native_draws\": "+before.frames)&&report.contains("\"frame_valid\": true"),"actual snapshot JSON");
        StreamingRoute.Move shift=r.prepareMove(c,0,-1,KEEP_POSE);check(shift!=null&&!r.canWalk(c),"explicit shift freeze");
        StreamingRoute.MoveResult shifted=r.executeMove(shift);check(shifted.status==OK&&shifted.confirmed&&shifted.visible,"actual KeepPose "+shifted.status);check(r.info().revision==2&&r.info().x==0&&!r.info().frameValid,"new window awaiting frame");pose(before,r.info());
        draw(r,c,true);check(r.canWalk(c),"new first frame");
        // The native old window/position is confirmed after actual refused far KeepPose.
        Info old=checked(nativeStreamingInfo(sid),sid);StreamingRoute.Move bad=r.prepareMove(c,1000,1000,KEEP_POSE);
        StreamingRoute.MoveResult declined=r.executeMove(bad);check(declined.status==MOVE_REFUSED&&declined.confirmed&&r.info().sameWindow(old),"native refusal retained");pose(old,r.info());
        int count=nativeApi.moves;StreamingRoute.Move cancelled=r.prepareMove(c,-1,-1,KEEP_POSE);check(cancelled!=null,"prepare old");r.foreground(false);check(r.executeMove(cancelled).status==SKIPPED&&nativeApi.moves==count,"pre-dispatch focus cancellation");r.foreground(true);
        // Native target teleport and exact pose/state survive actual context release and new generation.
        StreamingRoute.Move far=r.prepareMove(c,MAX_CENTER,-MAX_CENTER,TELEPORT);check(far!=null,"edge teleport");check(r.executeMove(far).status==OK&&r.info().revision==3,"far explicit move");draw(r,c,true);long farDigest=pixelDigest();Info farOld=r.info();
        StreamingRoute.Context retired=r.pause();r.releaseGl(retired);check(nativeApi.releases==1&&nativeStreamingInfo(sid)[2]==0,"release exact");check(destroy(0)&&create(0),"new EGL");StreamingRoute.Context c2=r.attachContext();ready(r,c2);check(c2.generation>c.generation&&pixelDigest()==farDigest,"same CPU context recreation pixels");pose(farOld,r.info());
        check(r.frame(c,0,0,0,0,0,true)==SKIPPED,"old route generation blocked");
        // Destroy EGL without release. Next onSurfaceCreated explicitly abandons exact retired owner.
        r.pause();check(destroy(0)&&create(0),"lost EGL replaced");StreamingRoute.Context c3=r.attachContext();ready(r,c3);check(nativeApi.abandons==1&&c3.generation>c2.generation&&pixelDigest()==farDigest,"abandon exact and reconstruct");
        // A move already authorized may finish after focus loss, but must not publish as visible.
        StreamingRoute.Move delayed=r.prepareMove(c3,MAX_CENTER-1,-MAX_CENTER,TELEPORT);check(delayed!=null,"prepare delayed");nativeApi.beforeMove=()->r.foreground(false);
        StreamingRoute.MoveResult completed=r.executeMove(delayed);check(completed.status==OK&&completed.confirmed&&!completed.visible&&r.info().revision==4,"stale visible but actual commit settled");
        r.foreground(true);draw(r,c3,true);check(r.canWalk(c3),"resume actual moved window");
        r.releaseGl(r.pause());r.requestClose();check(r.closeWorker()&&nativeStreamingInfo(sid)==null&&nativeApi.closes==1,"exact native close");check(destroy(0),"final EGL cleanup");
        // Strong close gate: live owner remains intact; even a failed foreign-context draw cannot publish stale facts.
        StreamingRoute r2=new StreamingRoute(nativeApi);check(r2.openWorker()==OK,"second native session");long sid2=r2.session();
        check(create(0),"second EGL owner");StreamingRoute.Context c4=r2.attachContext();ready(r2,c4);
        r2.requestClose();int oldCloses=nativeApi.closes,oldAbandons=nativeApi.abandons;
        check(!r2.closeWorker()&&nativeApi.closes==oldCloses&&nativeApi.abandons==oldAbandons,"live owner cannot close/abandon");
        StreamingRoute.Context stopped=r2.pause();check(!r2.closeWorker()&&nativeApi.abandons==oldAbandons,"retirement not yet proven");
        check(destroy(0),"owner actually retired");r2.glThreadStopped(stopped);
        check(r2.closeWorker()&&nativeStreamingInfo(sid2)==null&&nativeApi.abandons==oldAbandons+1&&nativeApi.closes==oldCloses+1,"known retired exact abandon/close");
        StreamingRoute r3=new StreamingRoute(nativeApi);check(r3.openWorker()==OK&&create(0),"third session owner");StreamingRoute.Context c5=r3.attachContext();ready(r3,c5);
        check(create(1),"foreign EGL context");check(r3.frame(c5,.05f,0,1,0,0,false)==STALE_CONTEXT&&r3.info()==null&&!r3.canWalk(c5),"negative frame cannot show stale metrics or position");
        check(makeCurrent(0)&&destroy(1),"return owner");r3.releaseGl(r3.pause());r3.requestClose();check(r3.closeWorker()&&destroy(0),"cleanup third exact owner");
        System.out.println("PASS "+checks+" actual StreamingRoute + JNI/EGL checks, "+nativeApi.frames+" native frames, "+nativeApi.moves+" explicit native moves, "+nativeApi.queries+" sampled/status queries; pixel digests "+digest+" / "+farDigest);
    }
}

// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;
import java.util.Arrays;
import java.util.concurrent.*;
import java.util.concurrent.atomic.AtomicReference;
import static io.opencore.voxelpreview.StreamingPreviewActivity.*;
import static io.opencore.voxelpreview.StreamingHostEgl.*;
public class StreamingHostTest {
    static int checks=0;
    static synchronized void check(boolean b,String s){checks++;if(!b)throw new AssertionError(s);}
    static void status(int a,int b,String s){check(a==b,s+" status="+a+" expected="+b);}
    static void validate(long[] v,long id){
        check(v!=null&&v.length==35,"info length");check(v[0]==1&&v[1]==id&&v[2]>=0&&v[3]>=1,"info identity");
        check(v[4]==1&&v[5]==0&&Math.abs(v[6])<=1874999&&Math.abs(v[7])<=1874999,"signed frame");
        check(v[8]==9&&v[9]==0&&v[10]==73728&&v[11]>=73728&&v[11]<=155708&&v[12]<=74268,"owner limits");
        check(v[13]==0||v[13]==1,"frame valid");
        check(v[14]>=0&&v[32]>=0&&v[32]<=1048576&&v[33]>=73728&&v[33]<=147456&&v[34]>=0&&v[34]<=155708,"owner metrics");
        for(int i=27;i<30;i++)check(Double.isFinite(Double.longBitsToDouble(v[i])),"global finite");
        for(int i=30;i<32;i++)check(v[i]>=0&&v[i]<=0xffffffffL&&Float.isFinite(Float.intBitsToFloat((int)v[i])),"angle finite");
        if(v[13]==0){for(int i=15;i<=26;i++)check(v[i]==0,"stale render metric");}
        else {
            check(v[2]>0&&v[14]>0&&v[15]>0&&v[16]>0&&v[17]==0&&v[18]>0&&v[18]<=9,"actual render report");
            check(v[19]+v[20]==9&&v[19]>=0&&v[20]>=0&&v[21]>=0,"section work");
            check(v[22]>=0&&v[22]<=2097152&&v[23]>=0&&v[23]<=294912&&v[24]>0&&v[24]<=294912&&v[25]>=0&&v[25]<=1048576&&v[26]>=0&&v[26]<=9,"render bounds");
        }
    }
    static long[] info(long id){long[] v=nativeStreamingInfo(id);validate(v,id);return v;}
    static void samePose(long[] a,long[] b,String label){for(int i=27;i<=31;i++)check(a[i]==b[i],label+" pose "+i);}
    static void sameWindow(long[] a,long[] b,String label){for(int i:new int[]{1,2,3,4,5,6,7,8,9,10,13,14})check(a[i]==b[i],label+" window "+i);samePose(a,b,label);}
    static void draw(long id,long gen,float dt,float strafe,float forward,float yaw,float pitch){status(nativeStreamingFrame(id,gen,dt,strafe,forward,yaw,pitch,160,120),0,"real EGL frame");}
    static void await(CountDownLatch l)throws Exception{check(l.await(15,TimeUnit.SECONDS),"latch");}
    public static void main(String[]args)throws Exception{
        check(nativeStreamingOpen(2027,Integer.MAX_VALUE,0)==-1,"invalid open coord");
        long id=nativeStreamingOpen(2027,-1,-1);check(id>0,"open");
        check(nativeStreamingOpen(2027,-1,-1)==-3,"second open");
        long[] initial=info(id);check(initial[2]==0&&initial[3]==1&&initial[6]==-1&&initial[7]==-1&&initial[14]==0,"initial window");
        status(nativeStreamingRendererCreate(id,1),-4,"no EGL");
        status(nativeStreamingRendererCreate(id,0),-1,"invalid gen");
        status(nativeStreamingMove(id,1,0,-1,0),-4,"no context move");
        status(nativeStreamingFrame(id,1,0,0,0,0,0,160,120),-4,"no context frame");
        sameWindow(initial,info(id),"no EGL failures");
        check(create(0),"egl slot0");status(nativeStreamingRendererCreate(id,1),0,"create gen1");
        status(nativeStreamingRendererCreate(id,2),-4,"no implicit takeover");
        status(nativeStreamingRendererCreate(id,1),-4,"duplicate gen");
        long[] pre=info(id);status(nativeStreamingClose(id),-4,"close active owner refused");sameWindow(pre,info(id),"active close retained");status(nativeStreamingFrame(id,1,Float.NaN,0,0,0,0,160,120),-1,"NaN");
        status(nativeStreamingFrame(id,1,0,0,0,0,0,0,120),-1,"invalid viewport");
        status(nativeStreamingFrame(id,2,0,0,0,0,0,160,120),-4,"stale gen");
        sameWindow(pre,info(id),"bad controls");
        draw(id,1,0,0,0,0,0);long digest=pixelDigest();check(digest>=0&&nonSky()>0,"visible original pixels");
        long[] first=info(id);check(first[13]==1&&first[19]==9&&first[20]==0&&first[21]>0,"initial upload");
        draw(id,1,0,0,0,0,0);long[] stable=info(id);check(pixelDigest()==digest&&stable[19]==0&&stable[20]==9&&stable[21]==0,"stable cache and pixels");
        status(nativeStreamingMove(id,1,-1,-1,0),-8,"same center no-op");sameWindow(stable,info(id),"noop");
        status(nativeStreamingMove(id,1,0,-1,0),0,"overlap KeepPose");
        long[] shifted=info(id);check(shifted[3]==2&&shifted[6]==0&&shifted[7]==-1&&shifted[13]==0,"committed shift");
        samePose(stable,shifted,"KeepPose");
        draw(id,1,0,0,0,0,0);long[] retained=info(id);check(retained[19]==9&&retained[20]==0,"radius1 overlap all member neighbor signatures change");
        status(nativeStreamingMove(id,1,1000,1000,0),-5,"far KeepPose refused");sameWindow(retained,info(id),"refusal");
        status(nativeStreamingMove(id,1,0,-1,2),-1,"invalid mode");sameWindow(retained,info(id),"invalid mode retained");
        status(nativeStreamingMove(id,1,Integer.MIN_VALUE,0,1),-1,"invalid extreme");sameWindow(retained,info(id),"invalid extreme retained");
        long before=info(id)[27];draw(id,1,0,0,0,(float)(Math.PI/2),0);for(int i=0;i<16;i++)draw(id,1,.1f,0,1,0,0);
        check(info(id)[27]!=before&&info(id)[3]==2,"actual read-only walking");
        status(nativeStreamingMove(id,1,1874999,-1874999,1),0,"explicit far teleport");
        long[] tele=info(id);check(tele[3]==3&&tele[6]==1874999&&tele[7]==-1874999&&tele[13]==0,"teleport commit");
        check(Math.abs(Double.longBitsToDouble(tele[27]))>29_999_900&&Math.abs(Double.longBitsToDouble(tele[29]))>29_999_900,"precise far coordinates");
        draw(id,1,0,0,0,0,0);long farDigest=pixelDigest();check(farDigest>=0&&nonSky()>0,"far rendered");
        long[] far=info(id);
        check(create(1),"unshared EGL slot1");
        status(nativeStreamingFrame(id,1,0.1f,0,1,0,0,160,120),-4,"foreign EGL frame");
        status(nativeStreamingMove(id,1,1874998,-1874999,1),-4,"foreign EGL move");
        status(nativeStreamingRelease(id,1),-4,"foreign EGL release");
        sameWindow(far,info(id),"foreign no state mutation");
        check(makeCurrent(0)&&destroy(1),"restore EGL");draw(id,1,0,0,0,0,0);check(pixelDigest()==farDigest,"restored exact pixels");
        status(nativeStreamingRelease(id,1),0,"release gen1");long[] paused=info(id);check(paused[2]==0&&paused[3]==3&&paused[13]==0,"pause retains CPU");
        status(nativeStreamingRendererCreate(id,1),-4,"generation cannot recycle");
        check(destroy(0)&&create(0),"new EGL lifetime");status(nativeStreamingRendererCreate(id,2),0,"create gen2");
        draw(id,2,0,0,0,0,0);check(pixelDigest()==farDigest,"context replay exact pixels");
        check(destroy(0),"lost EGL without release");status(nativeStreamingAbandon(id,2),0,"explicit abandon");
        check(info(id)[2]==0,"abandon retires");
        check(create(0),"new EGL after abandon");status(nativeStreamingRendererCreate(id,3),0,"create gen3");
        status(nativeStreamingFrame(id,2,0,0,0,0,0,160,120),-4,"old gen after context loss");
        draw(id,3,0,0,0,0,0);check(pixelDigest()==farDigest,"abandon replay exact");
        status(nativeStreamingRelease(id,3),0,"release gen3");check(destroy(0),"destroy main context");

        // Old GL thread, explicitly retired, cannot act after new owner claims.
        CountDownLatch active=new CountDownLatch(1),go=new CountDownLatch(1);AtomicReference<Throwable> failure=new AtomicReference<>();
        Thread old=new Thread(()->{try{
            check(create(0),"old thread EGL");status(nativeStreamingRendererCreate(id,4),0,"old gen4");
            draw(id,4,0,0,0,0,0);check(makeCurrent(-1),"old unbind");active.countDown();await(go);
            check(makeCurrent(0),"old rebind");
            status(nativeStreamingFrame(id,4,.1f,0,1,0,0,160,120),-4,"old thread frame");
            status(nativeStreamingMove(id,4,0,0,1),-4,"old thread move");
            status(nativeStreamingRelease(id,4),-4,"old thread release");check(destroy(0),"old destruction");
        }catch(Throwable t){failure.set(t);active.countDown();}});
        old.start();await(active);if(failure.get()!=null)throw new AssertionError(failure.get());
        status(nativeStreamingAbandon(id,4),0,"retire gen4");
        check(create(0),"new owner EGL");status(nativeStreamingRendererCreate(id,5),0,"new owner gen5");
        draw(id,5,0,0,0,0,0);long[] owner5=info(id);go.countDown();old.join(15000);check(!old.isAlive(),"old completed");
        if(failure.get()!=null)throw new AssertionError(failure.get());sameWindow(owner5,info(id),"stale thread preserved");
        // Concurrent read-only info sees coherent atomic state under native mutex.
        AtomicReference<Throwable> readFail=new AtomicReference<>();
        Thread poll=new Thread(()->{try{for(int i=0;i<1000;i++)info(id);}catch(Throwable t){readFail.set(t);}});poll.start();
        for(int i=0;i<30;i++)draw(id,5,0,0,0,0,0);poll.join(15000);check(!poll.isAlive()&&readFail.get()==null,"concurrent info");
        status(nativeStreamingRelease(id,5),0,"last release");status(nativeStreamingClose(id),0,"close");
        check(nativeStreamingInfo(id)==null,"stale info");status(nativeStreamingClose(id),-2,"stale close");
        long next=nativeStreamingOpen(2027,-1,-1);check(next>id,"session monotonic");status(nativeStreamingRendererCreate(next,1),0,"new session");
        draw(next,1,0,0,0,0,0);check(pixelDigest()==digest,"same seed replay");
        status(nativeStreamingFrame(id,5,0,0,0,0,0,160,120),-2,"stale CPU id");
        status(nativeStreamingRelease(next,1),0,"release new");status(nativeStreamingClose(next),0,"close new");
        check(destroy(0),"final context destroy");
        System.out.println("PASS actual JDK/EGL streaming JNI checks="+checks+" initialDigest="+digest+" farDigest="+farDigest+" signed move, readonly movement, exact context generations, foreign/stale and concurrent guards");
    }
}

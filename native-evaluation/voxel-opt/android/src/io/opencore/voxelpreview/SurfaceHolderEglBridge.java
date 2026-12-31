// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.graphics.PixelFormat;
import android.view.Surface;
import android.view.SurfaceHolder;
import java.util.concurrent.CompletableFuture;

/** Thin actual Android SurfaceHolder lifecycle adapter, not an Activity or
 * rendering route. UI explicitly selects test buffer and supplies already
 * authorized route tickets. Surface callback never opens/draws/swaps/attaches
 * by itself. Install from owning UI thread before surface creation. */
final class SurfaceHolderEglBridge implements SurfaceHolder.Callback {
    interface LifecycleListener {
        void onRevoking(EglOwnerLoop.SurfaceLease<Surface> lease); // revoke matching UI scope before barrier
        void onRetired(EglOwnerLoop.SurfaceLease<Surface> lease,EglOwnerLoop.Retirement result); // observe proof only
    }
    private final LifecycleListener listener;
    private final SurfaceHolder holder;private final EglOwnerLoop<Surface> loop;private final Thread ui;
    private EglOwnerLoop.Size selected;private Surface window;private boolean created,closed,paused;private int callbackWidth,callbackHeight,callbackFormat;
    private EglOwnerLoop.SurfaceLease<Surface> lease,draining;private EglOwnerLoop.Retirement lastLifecycleRetirement;
    SurfaceHolderEglBridge(SurfaceHolder holder,EglOwnerLoop<Surface> loop,long diagnosticBarrierMillis){this(holder,loop,diagnosticBarrierMillis,null);}
    SurfaceHolderEglBridge(SurfaceHolder holder,EglOwnerLoop<Surface> loop,long diagnosticBarrierMillis,LifecycleListener listener){
        // Retain original prototype constructor shape; this duration is NOT
        // an Android lifecycle deadline. Actual lifecycle drain is mandatory.
        if(holder==null||loop==null||diagnosticBarrierMillis<1||diagnosticBarrierMillis>10000)throw new IllegalArgumentException("diagnostic wait bounds");this.holder=holder;this.loop=loop;this.listener=listener;ui=Thread.currentThread();holder.addCallback(this);
    }
    private void ui(){if(Thread.currentThread()!=ui)throw new IllegalStateException("SurfaceHolder/UI owner thread");}
    /** Only explicit user-selected buffer size, not layout-derived auto size. */
    boolean selectSize(EglOwnerLoop.Size size){ui();finishDrainIfReady();if(closed||size==null||draining!=null||!loop.canSelectSize())return false;
        if(size.equals(selected)){publishIfExact();return true;}
        retireLease();if(!loop.canSelectSize())return false;
        selected=size;callbackWidth=0;callbackHeight=0;callbackFormat=0;
        holder.setFormat(PixelFormat.RGBA_8888);holder.setFixedSize(size.width,size.height);return true;
    }
    private boolean exactCallback(){return created&&selected!=null&&window!=null&&window.isValid()&&window==holder.getSurface()&&callbackFormat==PixelFormat.RGBA_8888&&callbackWidth==selected.width&&callbackHeight==selected.height;}
    private void publishIfExact(){if(!paused&&draining==null&&lease==null&&exactCallback())lease=loop.availableSurface(window,selected);}
    /** Explicit early lifecycle pause BEFORE surfaceDestroyed; stop admission
     * promptly, keep exact draining lease and do not block for GPU here. */
    void pauseAndRevoke(){ui();paused=true;beginDrain();}
    /** Called only for an explicit foreground resume. No native attach. */
    boolean resumeAvailability(){ui();finishDrainIfReady();if(closed||draining!=null||!loop.canSelectSize())return false;paused=false;publishIfExact();return true;}
    EglOwnerLoop.SurfaceLease<Surface> available(){ui();finishDrainIfReady();return !closed&&!paused&&exactCallback()&&loop.attachable(lease)?lease:null;}
    EglOwnerLoop.Retirement lastLifecycleRetirement(){ui();finishDrainIfReady();return lastLifecycleRetirement;}
    CompletableFuture<EglOwnerLoop.AttachOutcome> attach(EglOwnerLoop.AttachPort port){ui();return loop.attach(available(),port);}
    <T> CompletableFuture<EglOwnerLoop.CommandResult<T>> command(EglOwnerLoop.OwnerToken token,EglOwnerLoop.OwnerCommand<T> command){return loop.command(token,command);}
    CompletableFuture<EglOwnerLoop.Retirement> release(EglOwnerLoop.OwnerToken token){ui();return loop.release(token);}
    boolean currentOwner(EglOwnerLoop.OwnerToken token){return loop.currentOwner(token);}
    EglOwnerLoop.Phase phase(){return loop.phase();}
    private void beginDrain(){
        if(lease==null)return;if(draining!=null)throw new IllegalStateException("previous owner not drained");
        EglOwnerLoop.SurfaceLease<Surface> old=lease;lease=null;draining=old;
        try{if(listener!=null)listener.onRevoking(old);}finally{loop.beginRevoke(old);}
    }
    private void finishDrain(EglOwnerLoop.Retirement r){
        EglOwnerLoop.SurfaceLease<Surface> old=draining;draining=null;lastLifecycleRetirement=r;if(listener!=null)listener.onRetired(old,r);
    }
    private void finishDrainIfReady(){if(draining!=null){EglOwnerLoop.Retirement r=loop.drainProof(draining);if(r!=null)finishDrain(r);}}
    /** Mandatory owner no-touch barrier on Surface changes/destruction.
     * Keep unresolved old lease until worker no longer touches it. Android
     * requires this before callback returns: may ANR if driver truly hangs,
     * never return early on a timeout and never kill/guess context loss. */
    private void retireLease(){try{beginDrain();}finally{if(draining!=null){EglOwnerLoop.Retirement r=loop.revokeAndDrain(draining);finishDrain(r);}}}
    @Override public void surfaceCreated(SurfaceHolder h){ui();if(h!=holder||closed)return;retireLease();created=true;window=holder.getSurface();callbackWidth=0;callbackHeight=0;callbackFormat=0;}
    @Override public void surfaceChanged(SurfaceHolder h,int format,int width,int height){ui();if(h!=holder||closed||!created)return;
        Surface actual=holder.getSurface();boolean same=actual==window&&format==callbackFormat&&width==callbackWidth&&height==callbackHeight;
        if(!same)retireLease();window=actual;callbackFormat=format;callbackWidth=width;callbackHeight=height;
        if(!exactCallback()){retireLease();return;}finishDrainIfReady();publishIfExact();
    }
    @Override public void surfaceDestroyed(SurfaceHolder h){ui();if(h!=holder||closed)return;retireLease();created=false;window=null;callbackWidth=0;callbackHeight=0;callbackFormat=0;}
    /** Explicit callback detach, mandatory drain, no CPU close/cancel or
     * automatic renderer recreation. Shutdown only after proved cleanup. */
    EglOwnerLoop.Retirement detachCallbacks(){ui();if(!closed){retireLease();closed=true;created=false;window=null;holder.removeCallback(this);}return lastLifecycleRetirement;}
}

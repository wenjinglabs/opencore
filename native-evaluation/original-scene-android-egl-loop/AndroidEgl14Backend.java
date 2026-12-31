// SPDX-License-Identifier: Apache-2.0
package io.opencore.voxelpreview;

import android.opengl.EGL14;
import android.opengl.EGLConfig;
import android.opengl.EGLContext;
import android.opengl.EGLDisplay;
import android.opengl.EGLSurface;
import android.opengl.GLES20;
import android.view.Surface;

/** Explicit Android EGL14 owner-thread backend. It NEVER calls eglSwapBuffers:
 * the exact native presentation route owns the single explicit accepted swap.
 * No GLSurfaceView, pbuffer fallback, implicit resize, context sharing or
 * unowned eglTerminate on potentially shared app EGLDisplay. */
final class AndroidEgl14Backend implements EglOwnerLoop.Backend<Surface> {
    private static final int ES3_BIT=0x0040,GL_FRAMEBUFFER=0x8d40,GL_READ_FRAMEBUFFER=0x8ca8,GL_DRAW_FRAMEBUFFER=0x8ca9;
    private static final int GL_READ_BINDING=0x8caa,GL_DRAW_BINDING=0x8ca6,GL_FRAMEBUFFER_COMPLETE=0x8cd5,GL_BACK=0x0405;
    private static final int GL_FRAMEBUFFER_DEFAULT=0x8218,GL_UNSIGNED_NORMALIZED=0x8c17,GL_LINEAR=0x2601;
    private static final int MAX_CONFIGS=1024;
    private Thread owner;private Handle active;
    private static final class Handle implements EglOwnerLoop.EglHandle {
        EGLDisplay display=EGL14.EGL_NO_DISPLAY;EGLContext context=EGL14.EGL_NO_CONTEXT;EGLSurface surface=EGL14.EGL_NO_SURFACE;
        Surface window;EglOwnerLoop.Size size;int configId;boolean teardownAttempted;
        final AndroidDisplayRef ref=new AndroidDisplayRef();
    }
    private static final class EglFailure extends Exception {
        final String stage;final int error;EglFailure(String stage,int error){super(stage+":0x"+Integer.toHexString(error));this.stage=stage;this.error=error;}
    }
    private static boolean eq(Object a,Object b){return a!=null&&a.equals(b);}
    private static boolean noContext(){boolean none=eq(EGL14.eglGetCurrentContext(),EGL14.EGL_NO_CONTEXT)&&eq(EGL14.eglGetCurrentSurface(EGL14.EGL_DRAW),EGL14.EGL_NO_SURFACE)&&eq(EGL14.eglGetCurrentSurface(EGL14.EGL_READ),EGL14.EGL_NO_SURFACE)&&eq(EGL14.eglGetCurrentDisplay(),EGL14.EGL_NO_DISPLAY);return EGL14.eglGetError()==EGL14.EGL_SUCCESS&&none;}
    private boolean ownerThread(){if(owner==null)owner=Thread.currentThread();return owner==Thread.currentThread();}
    private static void egl(boolean ok,String stage)throws EglFailure{int error=EGL14.eglGetError();if(!ok||error!=EGL14.EGL_SUCCESS)throw new EglFailure(stage,error);}
    private static void gl(String stage)throws EglFailure{int error=GLES20.glGetError();if(error!=GLES20.GL_NO_ERROR)throw new EglFailure(stage,error);}
    private static int attr(EGLDisplay d,EGLConfig c,int attr)throws EglFailure{int[] v=new int[1];egl(EGL14.eglGetConfigAttrib(d,c,attr,v,0),"config "+attr);return v[0];}
    private static int surfaceAttr(Handle h,int a)throws EglFailure{int[] v=new int[1];egl(EGL14.eglQuerySurface(h.display,h.surface,a,v,0),"surface "+a);return v[0];}
    private static int contextAttr(Handle h,int a)throws EglFailure{int[] v=new int[1];egl(EGL14.eglQueryContext(h.display,h.context,a,v,0),"context "+a);return v[0];}
    /** EGL chooses minimum sizes, so inspect actual exact values. Choose
     * deterministic smallest matching EGL_CONFIG_ID; no retry other config. */
    private static EGLConfig choose(EGLDisplay d)throws EglFailure{
        int[] attrs={EGL14.EGL_SURFACE_TYPE,EGL14.EGL_WINDOW_BIT,EGL14.EGL_RENDERABLE_TYPE,ES3_BIT,EGL14.EGL_RED_SIZE,8,EGL14.EGL_GREEN_SIZE,8,EGL14.EGL_BLUE_SIZE,8,EGL14.EGL_ALPHA_SIZE,8,EGL14.EGL_DEPTH_SIZE,0,EGL14.EGL_STENCIL_SIZE,0,EGL14.EGL_SAMPLE_BUFFERS,0,EGL14.EGL_SAMPLES,0,EGL14.EGL_NONE};
        int[] count=new int[1];egl(EGL14.eglChooseConfig(d,attrs,0,null,0,0,count,0),"config count");if(count[0]<1||count[0]>MAX_CONFIGS)throw new EglFailure("bounded config count",EGL14.EGL_BAD_CONFIG);
        EGLConfig[] configs=new EGLConfig[count[0]];egl(EGL14.eglChooseConfig(d,attrs,0,configs,0,configs.length,count,0),"config list");if(count[0]<1||count[0]>configs.length)throw new EglFailure("config enumeration",EGL14.EGL_BAD_CONFIG);
        EGLConfig best=null;int id=Integer.MAX_VALUE;int[] keys={EGL14.EGL_RED_SIZE,EGL14.EGL_GREEN_SIZE,EGL14.EGL_BLUE_SIZE,EGL14.EGL_ALPHA_SIZE,EGL14.EGL_BUFFER_SIZE,EGL14.EGL_DEPTH_SIZE,EGL14.EGL_STENCIL_SIZE,EGL14.EGL_SAMPLE_BUFFERS,EGL14.EGL_SAMPLES,EGL14.EGL_COLOR_BUFFER_TYPE};int[] wanted={8,8,8,8,32,0,0,0,0,EGL14.EGL_RGB_BUFFER};
        for(int i=0;i<count[0];i++){EGLConfig c=configs[i];if(c==null)continue;boolean exact=true;for(int j=0;j<keys.length;j++)if(attr(d,c,keys[j])!=wanted[j]){exact=false;break;}if(!exact||(attr(d,c,EGL14.EGL_SURFACE_TYPE)&EGL14.EGL_WINDOW_BIT)==0||(attr(d,c,EGL14.EGL_RENDERABLE_TYPE)&ES3_BIT)==0)continue;int x=attr(d,c,EGL14.EGL_CONFIG_ID);if(x>0&&x<id){id=x;best=c;}}
        if(best==null)throw new EglFailure("no exact RGBA8/no depth stencil samples ES3 window config",EGL14.EGL_BAD_CONFIG);return best;
    }
    private static boolean currentHandles(Handle h){return !h.teardownAttempted&&eq(EGL14.eglGetCurrentDisplay(),h.display)&&eq(EGL14.eglGetCurrentContext(),h.context)&&eq(EGL14.eglGetCurrentSurface(EGL14.EGL_DRAW),h.surface)&&eq(EGL14.eglGetCurrentSurface(EGL14.EGL_READ),h.surface);}
    private static void inspectEgl(Handle h)throws EglFailure{
        egl(true,"entry EGL error");if(!currentHandles(h)||!h.window.isValid())throw new EglFailure("not exact current EGL/window",EGL14.EGL_BAD_SURFACE);
        if(surfaceAttr(h,EGL14.EGL_WIDTH)!=h.size.width||surfaceAttr(h,EGL14.EGL_HEIGHT)!=h.size.height)throw new EglFailure("actual EGL surface size differs",EGL14.EGL_BAD_MATCH);
        if(surfaceAttr(h,EGL14.EGL_CONFIG_ID)!=h.configId||contextAttr(h,EGL14.EGL_CONFIG_ID)!=h.configId||surfaceAttr(h,EGL14.EGL_RENDER_BUFFER)!=EGL14.EGL_BACK_BUFFER)throw new EglFailure("actual config/back buffer differs",EGL14.EGL_BAD_MATCH);
    }
    private static int glInt(int key){int[] v=new int[1];GLES20.glGetIntegerv(key,v,0);return v[0];}
    private static int glAttach(int key){int[] v=new int[1];GLES20.glGetFramebufferAttachmentParameteriv(GL_DRAW_FRAMEBUFFER,GL_BACK,key,v,0);return v[0];}
    /** actual default GL FBO independently of EGL metadata. No depth transfer
     * and no implicit color space conversion. Immutable size is separately
     * queried via EGL. Binding state restored. */
    private static void inspectGl()throws EglFailure{
        gl("preexisting GL");int read=glInt(GL_READ_BINDING),draw=glInt(GL_DRAW_BINDING);gl("default bindings");
        boolean ok=false;EglFailure problem=null;
        try{GLES20.glBindFramebuffer(GL_FRAMEBUFFER,0);gl("bind default");
            int major=glInt(0x821b);int status=GLES20.glCheckFramebufferStatus(GL_DRAW_FRAMEBUFFER);gl("GL ES/default complete");
            if(major<3||status!=GL_FRAMEBUFFER_COMPLETE)throw new EglFailure("actual default framebuffer incomplete or ES<3",0);
            int type=glAttach(0x8cd0),encoding=glAttach(0x8210),component=glAttach(0x8211);int[] rgba={glAttach(0x8212),glAttach(0x8213),glAttach(0x8214),glAttach(0x8215)};
            int[] bits={glInt(0x0d52),glInt(0x0d53),glInt(0x0d54),glInt(0x0d55),glInt(0x0d56),glInt(0x0d57),glInt(0x80a8),glInt(0x80a9)};gl("actual default color/sample bits");
            ok=type==GL_FRAMEBUFFER_DEFAULT&&encoding==GL_LINEAR&&component==GL_UNSIGNED_NORMALIZED&&java.util.Arrays.equals(rgba,new int[]{8,8,8,8})&&java.util.Arrays.equals(bits,new int[]{8,8,8,8,0,0,0,0});
        }catch(EglFailure e){problem=e;}
        finally{GLES20.glBindFramebuffer(GL_READ_FRAMEBUFFER,read);GLES20.glBindFramebuffer(GL_DRAW_FRAMEBUFFER,draw);gl("restore framebuffer bindings");}
        if(problem!=null)throw problem;if(!ok)throw new EglFailure("actual default not linear single-sample RGBA8/no depth-stencil",0);
    }
    @Override public EglOwnerLoop.Creation create(Surface surface,EglOwnerLoop.Size exact){
        if(!ownerThread()||active!=null)return EglOwnerLoop.Creation.uncertain("wrong EGL owner or existing context");
        if(surface==null||!surface.isValid())return EglOwnerLoop.Creation.refused("invalid caller surface");
        if(!noContext())return EglOwnerLoop.Creation.uncertain("owner thread has foreign EGL state");
        Handle h=new Handle();h.window=surface;h.size=exact;active=h;
        try{egl(true,"entry EGL error");h.display=EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY);egl(h.display!=null&&!eq(h.display,EGL14.EGL_NO_DISPLAY),"get display");int[] major=new int[1],minor=new int[1];if(!h.ref.beginAcquire())throw new EglFailure("display ref acquisition gate",0);boolean initialized=EGL14.eglInitialize(h.display,major,0,minor,0);int initError=EGL14.eglGetError();
            if(!h.ref.finishAcquire(initialized&&initError==EGL14.EGL_SUCCESS))throw new EglFailure("initialize display ownership uncertain",initError);
            egl(EGL14.eglBindAPI(EGL14.EGL_OPENGL_ES_API),"bind OpenGL ES");EGLConfig cfg=choose(h.display);h.configId=attr(h.display,cfg,EGL14.EGL_CONFIG_ID);
            int[] ctxAttrs={EGL14.EGL_CONTEXT_CLIENT_VERSION,3,EGL14.EGL_NONE};h.context=EGL14.eglCreateContext(h.display,cfg,EGL14.EGL_NO_CONTEXT,ctxAttrs,0);egl(h.context!=null&&!eq(h.context,EGL14.EGL_NO_CONTEXT),"create ES3 context");
            // One actual window creation. Default EGL linear intent verified
            // by actual GL attachment; no retry alternative color/config.
            h.surface=EGL14.eglCreateWindowSurface(h.display,cfg,surface,new int[]{EGL14.EGL_NONE},0);egl(h.surface!=null&&!eq(h.surface,EGL14.EGL_NO_SURFACE),"create window surface");
            egl(EGL14.eglMakeCurrent(h.display,h.surface,h.surface,h.context),"make current exact draw/read");inspectEgl(h);inspectGl();return EglOwnerLoop.Creation.ready(h);
        }catch(EglFailure|RuntimeException e){String reason=e.getMessage()==null?"EGL creation failed":e.getMessage();boolean clean=cleanup(h,false).clean;if(clean){active=null;return EglOwnerLoop.Creation.refused(reason);}return EglOwnerLoop.Creation.uncertain(reason+"; cleanup not proven");}
    }
    @Override public boolean current(EglOwnerLoop.EglHandle handle,Surface surface,EglOwnerLoop.Size size){
        if(!ownerThread()||handle!=active||active==null||active.window!=surface||!active.size.equals(size))return false;
        try{inspectEgl(active);return true;}catch(EglFailure|RuntimeException e){return false;}
    }
    /** For a created context, proof requires explicit successful unbind,
     * observed no current context/draw/read/display and successful destroy
     * of our exclusive context. eglReleaseThread alone is never proof. */
    private Cleanup cleanup(Handle h,boolean requireContext){
        h.teardownAttempted=true;boolean hasContext=h.context!=null&&!eq(h.context,EGL14.EGL_NO_CONTEXT);boolean hasSurface=h.surface!=null&&!eq(h.surface,EGL14.EGL_NO_SURFACE);boolean needUnbind=hasContext||hasSurface;
        boolean unbound=false,contextDestroyed=false,surfaceDestroyed=!hasSurface,released=false;
        try{
            EGLContext current=EGL14.eglGetCurrentContext();
            if(!eq(current,EGL14.EGL_NO_CONTEXT)&&!eq(current,h.context))return new Cleanup(false,false,"foreign current context; untouched");
            if(needUnbind){if(h.display==null||eq(h.display,EGL14.EGL_NO_DISPLAY))return new Cleanup(false,false,"missing creating display");
                boolean ok=EGL14.eglMakeCurrent(h.display,EGL14.EGL_NO_SURFACE,EGL14.EGL_NO_SURFACE,EGL14.EGL_NO_CONTEXT);int error=EGL14.eglGetError();unbound=ok&&error==EGL14.EGL_SUCCESS&&noContext();}
            else unbound=noContext();
            if(!unbound)return new Cleanup(false,false,"actual unbind not proven");
            if(hasContext){boolean ok=EGL14.eglDestroyContext(h.display,h.context);int error=EGL14.eglGetError();contextDestroyed=ok&&error==EGL14.EGL_SUCCESS&&noContext();if(contextDestroyed)h.context=EGL14.EGL_NO_CONTEXT;}
            if(hasSurface){boolean ok=EGL14.eglDestroySurface(h.display,h.surface);int error=EGL14.eglGetError();surfaceDestroyed=ok&&error==EGL14.EGL_SUCCESS;if(surfaceDestroyed)h.surface=EGL14.EGL_NO_SURFACE;}
            // Android platform EGL display initialization is ref-counted. Balance
            // only one successfully acquired own reference after objects retired.
            boolean objectsGone=unbound&&(!hasContext||contextDestroyed)&&surfaceDestroyed;
            if(h.ref.beginRelease(objectsGone)){boolean ok=EGL14.eglTerminate(h.display);int error=EGL14.eglGetError();h.ref.finishRelease(ok&&error==EGL14.EGL_SUCCESS);}
            boolean ok=EGL14.eglReleaseThread();int error=EGL14.eglGetError();released=ok&&error==EGL14.EGL_SUCCESS&&noContext();
        }catch(RuntimeException e){return new Cleanup(contextDestroyed,false,"EGL retirement exception");}
        // A failed/unknown initialization or termination remains quarantined;
        // do not decrement other clients' references or acquire another.
        boolean clean=unbound&&(!hasContext||contextDestroyed)&&surfaceDestroyed&&h.ref.clear()&&released&&(!requireContext||contextDestroyed);
        return new Cleanup(contextDestroyed,clean,clean?"explicit context/surface and own display ref retired":"EGL destroy/display ref/release not proven");
    }
    private static final class Cleanup{final boolean contextDestroyed,clean;final String reason;Cleanup(boolean c,boolean ok,String r){contextDestroyed=c;clean=ok;reason=r;}}
    @Override public EglOwnerLoop.Teardown destroy(EglOwnerLoop.EglHandle handle){
        if(!ownerThread()||handle!=active||active==null||active.teardownAttempted)return EglOwnerLoop.Teardown.failed("wrong/retired EGL handle");Cleanup c=cleanup(active,true);if(c.clean)active=null;return new EglOwnerLoop.Teardown(c.contextDestroyed,c.clean,c.reason);
    }
}

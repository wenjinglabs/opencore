/* Host proof: compile the exact isolated production bridge. EGL/GL/Android
 * window and surface handoff calls are deterministic authored stand-ins;
 * actual concurrency stress targets only stats helper, not pre-existing debug counter. */
#include <assert.h>
#include <stdarg.h>
#include <stdio.h>
#include <math.h>
#include <sched.h>
#include "../egl_glfw_bridge.c"

typedef struct{int alive,id;} FakeContext;
typedef struct{int alive,pbuffer,w,h;ANativeWindow*window;}FakeSurface;
static FakeContext contexts[32];static FakeSurface surfaces[128];static int nc,ns,display_object,config_object;
static _Thread_local EGLContext current_context;static _Thread_local EGLSurface current_read,current_draw;
static _Thread_local EGLint last_error=EGL_SUCCESS;
static ANativeWindow window={1,800,600};static ANativeWindow *ready_window=&window;
static atomic_ullong ready_generation=1;static unsigned long long generation=1;
static atomic_int clock_calls,stats_lock_calls,get_context_calls,get_draw_calls,wait0_calls,wait100_calls;
static atomic_int clock_failure;static atomic_llong fake_now_ns=1000000000LL;
static int actual_swap_calls,actual_success_calls,pbuffer_success_calls,debug_log_count;
static int fail_window_next,fail_make_next,fail_interval_next,change_generation_on_swap;
static EGLint fail_swap_next;
static int64_t fake_swap_delay_ns;
static struct{unsigned long long seq;int frames;double avg,p95,min,max,fps;}logs[128];static size_t log_count;
int __real_pthread_mutex_lock(pthread_mutex_t*);
int __wrap_pthread_mutex_lock(pthread_mutex_t*m){if(m==&g_egl_lock)atomic_fetch_add(&stats_lock_calls,1);return __real_pthread_mutex_lock(m);}
int __wrap_clock_gettime(clockid_t id,struct timespec*ts){assert(id==CLOCK_MONOTONIC||id==CLOCK_THREAD_CPUTIME_ID);atomic_fetch_add(&clock_calls,1);if(atomic_exchange(&clock_failure,0))return -1;int64_t n=atomic_load(&fake_now_ns);ts->tv_sec=(time_t)(n/1000000000LL);ts->tv_nsec=(long)(n%1000000000LL);return 0;}
int __android_log_print(int priority,const char*tag,const char*fmt,...){(void)priority;assert(!strcmp(tag,TAG));if(!strncmp(fmt,"swap#",5))debug_log_count++;if(strncmp(fmt,"stats#",6))return 0;
    assert(!strcmp(fmt,"stats#%llu frames=%d avg=%.2fms p95=%.2fms min=%.2fms max=%.2fms fps=%.1f"));assert(log_count<sizeof(logs)/sizeof(logs[0]));va_list ap;va_start(ap,fmt);size_t i=log_count++;logs[i].seq=va_arg(ap,unsigned long long);logs[i].frames=va_arg(ap,int);logs[i].avg=va_arg(ap,double);logs[i].p95=va_arg(ap,double);logs[i].min=va_arg(ap,double);logs[i].max=va_arg(ap,double);logs[i].fps=va_arg(ap,double);va_end(ap);assert(logs[i].frames==300);return 0;
}
int32_t ANativeWindow_setBuffersGeometry(ANativeWindow*w,int32_t width,int32_t height,int32_t format){assert(w&&width>0&&height>0);(void)format;return 0;}
unsigned long long opencore_surface_wait(int ms){if(ms==0)atomic_fetch_add(&wait0_calls,1);else if(ms==100)atomic_fetch_add(&wait100_calls,1);else assert(ms==3000);return atomic_load(&ready_generation);}
void *opencore_surface_acquire(unsigned long long*gen,int*w,int*h){if(gen)*gen=generation;if(w)*w=ready_window?ready_window->width:0;if(h)*h=ready_window?ready_window->height:0;if(ready_window)ready_window->refs++;return ready_window;}
void opencore_surface_release(void*v){ANativeWindow*w=v;assert(w&&w->refs>1);w->refs--;}
void opencore_surface_size(int*w,int*h){if(w)*w=ready_window?ready_window->width:0;if(h)*h=ready_window?ready_window->height:0;}
float opencore_surface_render_scale(void){return 1.0f;}
void opencore_surface_map_pointer(float x,float y,float*ox,float*oy){if(ox)*ox=x;if(oy)*oy=y;}
int opencore_input_drain(OcInputEvent*e,int n){(void)e;(void)n;return 0;}
int opencore_android_key_to_glfw(int n){return n;}
static EGLDisplay dpy(void){return (EGLDisplay)&display_object;}
static EGLConfig cfg(void){return (EGLConfig)&config_object;}
EGLDisplay eglGetDisplay(EGLNativeDisplayType t){assert(t==EGL_DEFAULT_DISPLAY);return dpy();}
EGLBoolean eglInitialize(EGLDisplay d,EGLint*a,EGLint*b){assert(d==dpy());if(a)*a=1;if(b)*b=5;return EGL_TRUE;}
EGLBoolean eglChooseConfig(EGLDisplay d,const EGLint*attrs,EGLConfig*c,EGLint max,EGLint*n){assert(d==dpy()&&attrs&&max>0);*c=cfg();*n=1;return EGL_TRUE;}
EGLContext eglCreateContext(EGLDisplay d,EGLConfig c,EGLContext share,const EGLint*attrs){assert(d==dpy()&&c==cfg()&&attrs);if(share!=EGL_NO_CONTEXT)assert(((FakeContext*)share)->alive);assert(nc<32);contexts[nc]=(FakeContext){1,nc+1};return (EGLContext)&contexts[nc++];}
EGLBoolean eglDestroyContext(EGLDisplay d,EGLContext c){assert(d==dpy()&&c!=EGL_NO_CONTEXT);((FakeContext*)c)->alive=0;return EGL_TRUE;}
static EGLSurface surface_new(int pbuf,int w,int h,ANativeWindow*window_ref){assert(ns<128);surfaces[ns]=(FakeSurface){1,pbuf,w,h,window_ref};return (EGLSurface)&surfaces[ns++];}
EGLSurface eglCreatePbufferSurface(EGLDisplay d,EGLConfig c,const EGLint*attrs){assert(d==dpy()&&c==cfg()&&attrs[0]==EGL_WIDTH&&attrs[2]==EGL_HEIGHT);return surface_new(1,attrs[1],attrs[3],NULL);}
EGLSurface eglCreateWindowSurface(EGLDisplay d,EGLConfig c,EGLNativeWindowType win,const EGLint*attrs){(void)attrs;assert(d==dpy()&&c==cfg()&&win);if(fail_window_next){fail_window_next=0;last_error=EGL_BAD_NATIVE_WINDOW;return EGL_NO_SURFACE;}ANativeWindow*w=(ANativeWindow*)(uintptr_t)win;return surface_new(0,w->width,w->height,w);}
EGLBoolean eglDestroySurface(EGLDisplay d,EGLSurface s){assert(d==dpy()&&s!=EGL_NO_SURFACE&&((FakeSurface*)s)->alive);((FakeSurface*)s)->alive=0;return EGL_TRUE;}
EGLBoolean eglMakeCurrent(EGLDisplay d,EGLSurface draw,EGLSurface read,EGLContext c){assert(d==dpy());if(c==EGL_NO_CONTEXT){assert(draw==EGL_NO_SURFACE&&read==EGL_NO_SURFACE);current_context=c;current_draw=draw;current_read=read;return EGL_TRUE;}
 assert(((FakeContext*)c)->alive&&draw!=EGL_NO_SURFACE&&read!=EGL_NO_SURFACE&&((FakeSurface*)draw)->alive&&((FakeSurface*)read)->alive);
 if(fail_make_next){fail_make_next=0;last_error=EGL_BAD_ACCESS;return EGL_FALSE;}current_context=c;current_draw=draw;current_read=read;return EGL_TRUE;}
EGLContext eglGetCurrentContext(void){atomic_fetch_add(&get_context_calls,1);return current_context;}
EGLSurface eglGetCurrentSurface(EGLint readdraw){atomic_fetch_add(&get_draw_calls,1);assert(readdraw==EGL_DRAW||readdraw==EGL_READ);return readdraw==EGL_DRAW?current_draw:current_read;}
EGLBoolean eglGetConfigAttrib(EGLDisplay d,EGLConfig c,EGLint key,EGLint*out){assert(d==dpy()&&c==cfg());if(key==EGL_NATIVE_VISUAL_ID)*out=0;else if(key==EGL_MIN_SWAP_INTERVAL)*out=0;else if(key==EGL_MAX_SWAP_INTERVAL)*out=4;else assert(0);return EGL_TRUE;}
EGLBoolean eglQueryContext(EGLDisplay d,EGLContext c,EGLint attr,EGLint*out){assert(d==dpy()&&c!=EGL_NO_CONTEXT&&attr==EGL_CONTEXT_CLIENT_VERSION);*out=3;return EGL_TRUE;}
EGLBoolean eglQuerySurface(EGLDisplay d,EGLSurface s,EGLint key,EGLint*out){assert(d==dpy()&&s!=EGL_NO_SURFACE&&((FakeSurface*)s)->alive);FakeSurface*f=s;if(key==EGL_WIDTH)*out=f->w;else if(key==EGL_HEIGHT)*out=f->h;else assert(0);return EGL_TRUE;}
EGLBoolean eglSwapInterval(EGLDisplay d,EGLint i){assert(d==dpy()&&i>=0);if(fail_interval_next){fail_interval_next=0;last_error=EGL_BAD_PARAMETER;return EGL_FALSE;}return EGL_TRUE;}
EGLint eglGetError(void){EGLint e=last_error;last_error=EGL_SUCCESS;return e;}
EGLBoolean eglSwapBuffers(EGLDisplay d,EGLSurface s){assert(d==dpy()&&s!=EGL_NO_SURFACE&&((FakeSurface*)s)->alive);actual_swap_calls++;if(fail_swap_next){last_error=fail_swap_next;fail_swap_next=0;return EGL_FALSE;}actual_success_calls++;if(fake_swap_delay_ns){atomic_fetch_add(&fake_now_ns,fake_swap_delay_ns);fake_swap_delay_ns=0;}if(((FakeSurface*)s)->pbuffer)pbuffer_success_calls++;if(change_generation_on_swap){change_generation_on_swap=0;generation++;atomic_store(&ready_generation,generation);}return EGL_TRUE;}
EGLBoolean eglTerminate(EGLDisplay d){assert(d==dpy());return EGL_TRUE;}
__eglMustCastToProperFunctionPointerType eglGetProcAddress(const char*name){(void)name;return NULL;}
void glGetIntegerv(GLenum n,GLint*v){assert(n==GL_VIEWPORT);v[0]=0;v[1]=0;v[2]=800;v[3]=600;}
const GLubyte*glGetString(GLenum n){assert(n==GL_VENDOR||n==GL_RENDERER||n==GL_VERSION);return (const GLubyte*)"authored-fake";}
GLsync glFenceSync(GLenum n,GLbitfield f){(void)n;(void)f;return NULL;}
GLenum glClientWaitSync(GLsync s,GLbitfield f,GLuint64 t){(void)s;(void)f;(void)t;return GL_TIMEOUT_EXPIRED;}
void glDeleteSync(GLsync s){(void)s;}

static void attach(void){ready_window=&window;generation++;atomic_store(&ready_generation,generation);}
static void detach(void){ready_window=NULL;generation++;atomic_store(&ready_generation,0);}
static void submit(OcEglContext*c,int64_t ns){atomic_fetch_add(&fake_now_ns,ns);opencore_egl_swap_buffers(c);}
static long long accepted(void){return Java_io_opencore_core_Native_nativeSubmittedFrames(NULL,NULL);}
static void clear_assert(void){assert(g_frame_stats_owner==NULL&&g_frame_stats_count==0&&g_frame_stats_last_ns==0);}
static void anchor_assert(OcEglContext*c){assert(g_frame_stats_owner==c&&g_frame_stats_count==0&&g_frame_stats_last_ns>0&&g_frame_stats_generation==c->bound_gen&&g_frame_stats_surface==c->surface);}
static void sample(OcEglContext*c){submit(c,10000000);assert(g_frame_stats_owner==c&&g_frame_stats_count>=1);}
static void fresh(OcEglContext*c){frame_stats_reset(c);submit(c,10000000);anchor_assert(c);sample(c);}
static int eq(double a,double b){return fabs(a-b)<1e-8;}
static void disabled(void){OcEglContext*c=opencore_egl_create_context(NULL);assert(c&&c->stats_epoch==0);opencore_egl_make_current(c);OcEglContext*aux=opencore_egl_create_context(c);assert(aux&&aux->stats_epoch==0);
 int clocks=atomic_load(&clock_calls),locks=atomic_load(&stats_lock_calls),ctxq=atomic_load(&get_context_calls),drawq=atomic_load(&get_draw_calls),wait0=atomic_load(&wait0_calls);
 for(int i=0;i<301;i++)submit(c,10000000);
 submit(aux,10000000);fail_swap_next=EGL_BAD_ALLOC;submit(c,10000000);assert(accepted()==301&&actual_swap_calls==303&&pbuffer_success_calls==1&&debug_log_count==2);assert(log_count==0);clear_assert();
 assert(atomic_load(&clock_calls)==clocks&&atomic_load(&stats_lock_calls)==locks&&atomic_load(&get_context_calls)==ctxq&&atomic_load(&get_draw_calls)==drawq&&atomic_load(&wait0_calls)==wait0);
 // Detached/failed/rebound paths add no stats-specific lock/timer/query either.
 detach();submit(c,10000000);attach();submit(c,10000000);assert(accepted()==302);assert(atomic_load(&clock_calls)==clocks&&atomic_load(&stats_lock_calls)==locks&&atomic_load(&get_context_calls)==ctxq&&atomic_load(&get_draw_calls)==drawq&&atomic_load(&wait0_calls)==wait0);
 opencore_egl_terminate();clear_assert();free(c);free(aux);puts("PASS disabled flag: exact main successful counter, debug attempts, no opt-in timer/lock/query on stable or invalid/rebind paths");}

static void *helper_thread(void*value){OcEglContext*c=value;t_current_ctx=c;current_context=c->context;current_draw=current_read=c->surface;int64_t step=c->context==&contexts[0]?7000000LL:13000000LL;for(unsigned i=0;i<3000;i++){record_frame_stats(c,100000ULL+i,20000000000LL+(int64_t)i*step);if(i%3==0)sched_yield();}return NULL;}
static pthread_barrier_t alternating_barrier;
static void await_pair(void){int r=pthread_barrier_wait(&alternating_barrier);assert(r==0||r==PTHREAD_BARRIER_SERIAL_THREAD);}
static void *alternating_thread(void*value){OcEglContext*c=value;t_current_ctx=c;current_context=c->context;current_draw=current_read=c->surface;int64_t step=c->context==&contexts[0]?7000000LL:13000000LL;for(unsigned i=0;i<400;i++){await_pair();record_frame_stats(c,150000ULL+i,60000000000LL+(int64_t)i*step);await_pair();}return NULL;}

static void enabled(void){OcEglContext*c=opencore_egl_create_context(NULL);assert(c&&c->stats_epoch!=0);opencore_egl_make_current(c);assert(c->stats_epoch==g_frame_stats_epoch);OcEglContext*aux=opencore_egl_create_context(c);assert(aux&&aux->stats_epoch==0&&aux->is_pbuffer);
 submit(c,10000000);anchor_assert(c);for(int i=0;i<299;i++)submit(c,i<285?10000000:30000000);assert(log_count==0&&g_frame_stats_count==299);submit(c,30000000);assert(log_count==1&&g_frame_stats_count==0&&logs[0].seq==301&&eq(logs[0].avg,11.0)&&eq(logs[0].p95,10.0)&&eq(logs[0].min,10.0)&&eq(logs[0].max,30.0)&&eq(logs[0].fps,1000.0/11.0));
 for(int i=0;i<300;i++){submit(c,20000000);}
 assert(log_count==2&&logs[1].seq==601&&eq(logs[1].avg,20)&&eq(logs[1].p95,20));
 sample(c);int before_count=g_frame_stats_count;long long before=accepted();submit(aux,10000000);assert(g_frame_stats_count==before_count&&accepted()==before&&actual_swap_calls>accepted());
 // Stable repeated make-current and swap interval do not reset established window.
 opencore_egl_make_current(c);assert(g_frame_stats_count==before_count);assert(opencore_egl_swap_interval(1));clear_assert();fresh(c);before_count=g_frame_stats_count;assert(opencore_egl_swap_interval(1));assert(g_frame_stats_count==before_count);fail_interval_next=1;assert(!opencore_egl_swap_interval(2));assert(g_frame_stats_count==before_count);assert(opencore_egl_swap_interval(2));clear_assert();
 fresh(c);fail_interval_next=1;opencore_egl_make_current(c);assert(!c->interval_set);clear_assert();submit(c,10000000);anchor_assert(c);
 fresh(c);before=accepted();fail_swap_next=EGL_BAD_ALLOC;submit(c,10000000);assert(accepted()==before);clear_assert();submit(c,10000000);anchor_assert(c);
 sample(c);fail_swap_next=EGL_BAD_SURFACE;before=accepted();submit(c,10000000);assert(accepted()==before&&c->bound_gen==0);clear_assert();submit(c,10000000);anchor_assert(c);
 sample(c);before=accepted();int attempt=actual_swap_calls;detach();submit(c,10000000);assert(actual_swap_calls==attempt&&accepted()==before);clear_assert();attach();submit(c,10000000);anchor_assert(c);
 sample(c);attach();fail_window_next=1;before=accepted();submit(c,10000000);assert(c->is_pbuffer&&accepted()==before);clear_assert();submit(c,10000000);anchor_assert(c);
 sample(c);attach();fail_make_next=1;before=accepted();submit(c,10000000);assert(c->bound_gen==0&&accepted()==before);clear_assert();submit(c,10000000);anchor_assert(c);
 sample(c);before=accepted();change_generation_on_swap=1;submit(c,10000000);assert(accepted()==before+1);clear_assert();submit(c,10000000);anchor_assert(c);
 sample(c);current_context=EGL_NO_CONTEXT;before=accepted();submit(c,10000000);assert(accepted()==before+1);clear_assert();opencore_egl_make_current(c);submit(c,10000000);anchor_assert(c);
 sample(c);current_draw=aux->surface;submit(c,10000000);clear_assert();opencore_egl_make_current(c);submit(c,10000000);anchor_assert(c);
 sample(c);opencore_egl_make_current(NULL);clear_assert();opencore_egl_make_current(c);submit(c,10000000);anchor_assert(c);
 sample(c);fail_make_next=1;opencore_egl_make_current(aux);clear_assert();opencore_egl_make_current(c);submit(c,10000000);anchor_assert(c);
 sample(c);opencore_egl_make_current(aux);clear_assert();opencore_egl_make_current(c);submit(c,10000000);anchor_assert(c);
 // Verify the actual timestamp is after swap returns; existing independent
 // load telemetry shares the same done clock, not an extra stats clock.
 frame_stats_reset(c);int64_t tick=atomic_load(&fake_now_ns);fake_swap_delay_ns=7000000;int nc0=atomic_load(&clock_calls);submit(c,0);anchor_assert(c);assert(g_frame_stats_last_ns==tick+7000000&&atomic_load(&clock_calls)==nc0+1);
 c->load.wall_start=1;fake_swap_delay_ns=3000000;nc0=atomic_load(&clock_calls);submit(c,10000000);assert(c->load.swap_ns==3000000&&c->load.submitted==1&&atomic_load(&clock_calls)==nc0+2);c->load.wall_start=0;
 // Clock discontinuities produce a fresh anchor; finite 5s remains measured.
 sample(c);before_count=g_frame_stats_count;submit(c,FRAME_STATS_MAX_GAP_NS);assert(g_frame_stats_count==before_count+1);submit(c,FRAME_STATS_MAX_GAP_NS+1);anchor_assert(c);sample(c);submit(c,-1);anchor_assert(c);sample(c);atomic_store(&clock_failure,1);submit(c,10000000);clear_assert();submit(c,10000000);anchor_assert(c);
 // Two independent main contexts, shared stats ownership only; do not invoke actual concurrent debug swaps.
 OcEglContext*b=opencore_egl_create_context(NULL);assert(b&&b->stats_epoch==c->stats_epoch);sample(c);opencore_egl_make_current(b);clear_assert();submit(b,10000000);anchor_assert(b);opencore_egl_make_current(NULL);clear_assert();
 pthread_t t1,t2;size_t logs_before=log_count;int locks0=atomic_load(&stats_lock_calls);assert(!pthread_create(&t1,NULL,helper_thread,c)&&!pthread_create(&t2,NULL,helper_thread,b));assert(!pthread_join(t1,NULL)&&!pthread_join(t2,NULL));assert(g_frame_stats_count>=0&&g_frame_stats_count<300&&atomic_load(&stats_lock_calls)==locks0+6000);
 for(size_t i=logs_before;i<log_count;i++){assert(eq(logs[i].min,logs[i].max)&&eq(logs[i].avg,logs[i].min)&&eq(logs[i].p95,logs[i].min));assert(eq(logs[i].min,7.0)||eq(logs[i].min,13.0));}
 // Deterministic overlap: each round one event per owner, so no legitimate
 // window can have >1 interval; any mixed-owner 300 interval log is a failure.
 frame_stats_reset(c);frame_stats_reset(b);clear_assert();logs_before=log_count;locks0=atomic_load(&stats_lock_calls);assert(!pthread_barrier_init(&alternating_barrier,NULL,2));
 assert(!pthread_create(&t1,NULL,alternating_thread,c)&&!pthread_create(&t2,NULL,alternating_thread,b));assert(!pthread_join(t1,NULL)&&!pthread_join(t2,NULL));assert(!pthread_barrier_destroy(&alternating_barrier));assert(log_count==logs_before&&g_frame_stats_count<=1&&atomic_load(&stats_lock_calls)==locks0+800);
 frame_stats_reset(c);frame_stats_reset(b);clear_assert();t_current_ctx=c;current_context=c->context;current_draw=current_read=c->surface;
 for(unsigned i=0;i<=300;i++){record_frame_stats(c,200000ULL+i,90000000000LL+(int64_t)i*7000000LL);}
 assert(log_count==logs_before+1&&logs[logs_before].seq==200300ULL&&eq(logs[logs_before].avg,7)&&eq(logs[logs_before].p95,7));
 // Termination clears and advances epoch. A stale helper cannot resurrect.
 unsigned long long epoch=c->stats_epoch;opencore_egl_terminate();assert(g_frame_stats_epoch!=epoch);clear_assert();assert(opencore_egl_init());t_current_ctx=c;current_context=c->context;current_draw=current_read=c->surface;record_frame_stats(c,999999,40000000000LL);clear_assert();t_current_ctx=NULL;opencore_egl_terminate();free(c);free(aux);free(b);
 puts("PASS enabled: 300 exact intervals/nearest-rank p95, post-success main-only, generations/rebind/pbuffer/failure/current/draw/clock/interval/teardown reset, post-swap clock/load reuse and 6800 helper-only concurrent observations/pairwise isolation");
}
int main(int argc,char**argv){assert(argc==2);if(!strcmp(argv[1],"disabled"))disabled();else if(!strcmp(argv[1],"enabled"))enabled();else assert(0);return 0;}

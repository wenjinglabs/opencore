/* Source-only authored deterministic gate. Include the literal selected production
 * translation unit; only this executable interposes pthread mutex calls. */
#include <assert.h>
#include <limits.h>
#include <stdarg.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include "egl_glfw_bridge.c"

#ifndef OC_EXPECT_ATOMIC
#error "explicit authored A=0 / C=1 expectation"
#endif
#if OC_EXPECT_ATOMIC != 0 && OC_EXPECT_ATOMIC != 1
#error "bad arm"
#endif
#ifdef NDEBUG
#error "assertions required"
#endif

enum { ATTEMPT=1, PAUSED=2, ALLOW=4, DONE=8 };
enum Pause { NO_PAUSE, AFTER_LOCK, BEFORE_UNLOCK };
enum Kind { QUERY, SET_MODE, MOVE, GET_CURSOR, SET_CURSOR, SET_CALLBACK, SET_READY };
typedef struct {
    pthread_mutex_t mu;
    pthread_cond_t cv;
    unsigned flags;
    atomic_uint locks,unlocks;
    enum Kind kind;
    enum Pause pause;
    int arg,result;
    float dx,dy;
    double x,y;
    long long fn,returned;
} Job;

static _Thread_local Job *observed;
static atomic_uint log_count;
static atomic_int log_last;
int __real_pthread_mutex_lock(pthread_mutex_t *);
int __real_pthread_mutex_unlock(pthread_mutex_t *);

/* Monotonic waits are only bounded proof barriers. No durations are measured. */
static struct timespec deadline(void) {
    struct timespec t;assert(!clock_gettime(CLOCK_MONOTONIC,&t));
    t.tv_sec+=5;return t;
}
static void job_init(Job *j,enum Kind kind,enum Pause pause,int arg) {
    memset(j,0,sizeof(*j));
    assert(!pthread_mutex_init(&j->mu,NULL));
    pthread_condattr_t attr;assert(!pthread_condattr_init(&attr));
    assert(!pthread_condattr_setclock(&attr,CLOCK_MONOTONIC));
    assert(!pthread_cond_init(&j->cv,&attr));assert(!pthread_condattr_destroy(&attr));
    atomic_init(&j->locks,0);atomic_init(&j->unlocks,0);
    j->kind=kind;j->pause=pause;j->arg=arg;j->result=-99;
    j->dx=1.0f;j->dy=-2.0f;j->x=9876.0;j->y=-9876.0;
}
static void destroy_job(Job *j) {
    assert(!pthread_cond_destroy(&j->cv));assert(!pthread_mutex_destroy(&j->mu));
}
static void wait_locked(Job *j,unsigned bits) {
    struct timespec end=deadline();
    while ((j->flags&bits)!=bits)assert(!pthread_cond_timedwait(&j->cv,&j->mu,&end));
}
static void mark(Job *j,unsigned bits,int pause) {
    assert(!__real_pthread_mutex_lock(&j->mu));
    j->flags|=bits;assert(!pthread_cond_broadcast(&j->cv));
    if(pause)wait_locked(j,ALLOW);
    assert(!__real_pthread_mutex_unlock(&j->mu));
}
static void await(Job *j,unsigned bits) {
    assert(!__real_pthread_mutex_lock(&j->mu));
    wait_locked(j,bits);
    assert(!__real_pthread_mutex_unlock(&j->mu));
}
static int done(Job *j) {
    assert(!__real_pthread_mutex_lock(&j->mu));
    int v=(j->flags&DONE)!=0;
    assert(!__real_pthread_mutex_unlock(&j->mu));return v;
}
int __wrap_pthread_mutex_lock(pthread_mutex_t *m) {
    Job *j=(m==&g_input_cb_lock)?observed:NULL;
    if(j){atomic_fetch_add_explicit(&j->locks,1,memory_order_relaxed);mark(j,ATTEMPT,0);}
    int rc=__real_pthread_mutex_lock(m);
    if(j&&j->pause==AFTER_LOCK){assert(!rc);mark(j,PAUSED,1);}
    return rc;
}
int __wrap_pthread_mutex_unlock(pthread_mutex_t *m) {
    Job *j=(m==&g_input_cb_lock)?observed:NULL;
    if(j){
        atomic_fetch_add_explicit(&j->unlocks,1,memory_order_relaxed);
        if(j->pause==BEFORE_UNLOCK)mark(j,PAUSED,1);
    }
    return __real_pthread_mutex_unlock(m);
}
int __android_log_print(int priority,const char *tag,const char *format,...) {
    assert(priority==ANDROID_LOG_DEBUG && !strcmp(tag,TAG) && !strcmp(format,"pointer grab=%d"));
    va_list ap;va_start(ap,format);int v=va_arg(ap,int);va_end(ap);
    assert(v==0||v==1);atomic_store_explicit(&log_last,v,memory_order_relaxed);
    atomic_fetch_add_explicit(&log_count,1,memory_order_relaxed);
    return 0;
}
static int query(void) {
    int v=Java_io_opencore_core_Native_nativeIsPointerGrabbed(NULL,NULL);
    assert(v==JNI_FALSE||v==JNI_TRUE);return v==JNI_TRUE;
}
static void coords(double x,double y) {
    double a=0,b=0;opencore_glfw_get_cursor(&a,&b);assert(a==x&&b==y);
}
static void *perform(void *arg) {
    Job *j=arg;assert(!observed);observed=j;
    switch(j->kind){
        case QUERY:j->result=query();break;
        case SET_MODE:opencore_glfw_set_grabbing(j->arg);j->result=0;break;
        case MOVE:j->result=opencore_glfw_move_cursor(j->dx,j->dy,&j->x,&j->y);break;
        case GET_CURSOR:opencore_glfw_get_cursor(&j->x,&j->y);j->result=0;break;
        case SET_CURSOR:opencore_glfw_set_cursor(j->x,j->y);j->result=0;break;
        case SET_CALLBACK:j->returned=opencore_glfw_set_callback(j->arg,j->fn);j->result=0;break;
        case SET_READY:j->result=opencore_glfw_set_input_ready(j->arg);break;
    }
    observed=NULL;mark(j,DONE,0);return NULL;
}
static unsigned query_locks(void){return OC_EXPECT_ATOMIC?0u:1u;}
static void counts(Job *j,unsigned n) {
    assert(atomic_load_explicit(&j->locks,memory_order_relaxed)==n);
    assert(atomic_load_explicit(&j->unlocks,memory_order_relaxed)==n);
}
static pthread_t spawn(Job *j){pthread_t t;assert(!pthread_create(&t,NULL,perform,j));return t;}
static void join(pthread_t t){void *p=(void*)1;assert(!pthread_join(t,&p)&&!p);}
static void fake_cursor_callback(long long window,double x,double y){(void)window;(void)x;(void)y;abort();}

static void sequential(void) {
    assert(!query());
    const int seq[]={0,1,-1,INT_MAX,INT_MIN,0,1,0};
    unsigned old=atomic_load(&log_count);
    for(size_t i=0;i<sizeof(seq)/sizeof(seq[0]);i++){
        Job s,q;job_init(&s,SET_MODE,NO_PAUSE,seq[i]);perform(&s);counts(&s,1);
        job_init(&q,QUERY,NO_PAUSE,0);perform(&q);counts(&q,query_locks());
        assert(q.result==(seq[i]!=0)&&atomic_load(&log_last)==(seq[i]!=0));
        assert(atomic_load(&log_count)==old+i+1);destroy_job(&s);destroy_job(&q);
    }
    Job s,m,g,cb,r;
    job_init(&s,SET_CURSOR,NO_PAUSE,0);s.x=10;s.y=20;perform(&s);counts(&s,1);destroy_job(&s);
    job_init(&m,MOVE,NO_PAUSE,0);m.dx=1.25f;m.dy=-2.5f;perform(&m);counts(&m,1);
    assert(m.result==0&&m.x==9876&&m.y==-9876);destroy_job(&m);coords(10,20);
    opencore_glfw_set_grabbing(1);
    job_init(&m,MOVE,NO_PAUSE,0);m.dx=1.25f;m.dy=-2.5f;perform(&m);counts(&m,1);
    assert(m.result==1&&m.x==11.25&&m.y==17.5);destroy_job(&m);
    job_init(&m,MOVE,NO_PAUSE,0);m.dx=.75f;m.dy=2.5f;perform(&m);counts(&m,1);
    assert(m.result==1&&m.x==12&&m.y==20);destroy_job(&m);
    job_init(&g,GET_CURSOR,NO_PAUSE,0);perform(&g);counts(&g,1);assert(g.x==12&&g.y==20);destroy_job(&g);
    double v=-1;opencore_glfw_get_cursor(&v,NULL);assert(v==12);opencore_glfw_get_cursor(NULL,&v);assert(v==20);
    opencore_glfw_get_cursor(NULL,NULL);opencore_glfw_set_grabbing(0);
    job_init(&m,MOVE,NO_PAUSE,0);perform(&m);counts(&m,1);assert(!m.result&&m.x==9876&&m.y==-9876);destroy_job(&m);coords(12,20);
    job_init(&cb,SET_CALLBACK,NO_PAUSE,OC_CB_CURSOR_POS);cb.fn=(long long)(uintptr_t)fake_cursor_callback;
    perform(&cb);counts(&cb,1);assert(cb.returned==cb.fn);destroy_job(&cb);
    assert(!opencore_glfw_set_callback(OC_CB_CURSOR_POS,0));
    job_init(&r,SET_READY,NO_PAUSE,7);perform(&r);counts(&r,1);assert(r.result==1);destroy_job(&r);
    assert(opencore_glfw_set_input_ready(0)==0);
    assert(atomic_load(&log_count)==old+10);
    printf("SEQUENTIAL,8,%u,4,12,20,10\n",query_locks());
}
static void held_query(int value) {
    opencore_glfw_set_grabbing(value);
    assert(!__real_pthread_mutex_lock(&g_input_cb_lock));
    Job q;job_init(&q,QUERY,NO_PAUSE,0);pthread_t t=spawn(&q);
    if(OC_EXPECT_ATOMIC){await(&q,DONE);assert(q.result==value);counts(&q,0);}
    else {await(&q,ATTEMPT);assert(!done(&q));}
    assert(!__real_pthread_mutex_unlock(&g_input_cb_lock));join(t);
    assert(q.result==value);counts(&q,query_locks());destroy_job(&q);
    printf("HELD_QUERY,%d,%d,%u\n",value,OC_EXPECT_ATOMIC,query_locks());
}
static void held_controls(void) {
    opencore_glfw_set_grabbing(1);opencore_glfw_set_cursor(0,0);
    Job m;job_init(&m,MOVE,NO_PAUSE,0);
    assert(!__real_pthread_mutex_lock(&g_input_cb_lock));pthread_t t=spawn(&m);
    await(&m,ATTEMPT);assert(!done(&m));assert(!__real_pthread_mutex_unlock(&g_input_cb_lock));
    join(t);counts(&m,1);assert(m.result==1&&m.x==1&&m.y==-2);destroy_job(&m);
    Job s;job_init(&s,SET_MODE,NO_PAUSE,0);
    assert(!__real_pthread_mutex_lock(&g_input_cb_lock));t=spawn(&s);
    await(&s,ATTEMPT);assert(!done(&s));assert(!__real_pthread_mutex_unlock(&g_input_cb_lock));
    join(t);counts(&s,1);assert(!query());destroy_job(&s);coords(1,-2);
    puts("HELD_CONTROLS,1,1,1,-2,0");
}
static void publish(int old,int next,enum Pause p) {
    opencore_glfw_set_grabbing(old);
    Job s,q;job_init(&s,SET_MODE,p,next);pthread_t ts=spawn(&s);await(&s,PAUSED);
    job_init(&q,QUERY,NO_PAUSE,0);pthread_t tq=spawn(&q);
    int expect=OC_EXPECT_ATOMIC&&p==AFTER_LOCK?old:next;
    if(OC_EXPECT_ATOMIC){await(&q,DONE);assert(q.result==expect);counts(&q,0);}
    else {await(&q,ATTEMPT);assert(!done(&q));}
    mark(&s,ALLOW,0);join(ts);join(tq);
    counts(&s,1);counts(&q,query_locks());assert(q.result==expect&&query()==next);
    destroy_job(&q);destroy_job(&s);
    printf("PUBLISH,%d,%d,%s,%d,%d,%u,%d\n",old,next,p==AFTER_LOCK?"before-store":"after-store",OC_EXPECT_ATOMIC,expect,query_locks(),next);
}
static void lock_order(int old,int next,int set_first) {
    opencore_glfw_set_grabbing(old);opencore_glfw_set_cursor(0,0);
    Job s,m;job_init(&s,SET_MODE,set_first?AFTER_LOCK:NO_PAUSE,next);
    job_init(&m,MOVE,set_first?NO_PAUSE:AFTER_LOCK,0);
    Job *first=set_first?&s:&m,*second=set_first?&m:&s;
    pthread_t t1=spawn(first);await(first,PAUSED);pthread_t t2=spawn(second);
    await(second,ATTEMPT);assert(!done(second));mark(first,ALLOW,0);
    join(t1);join(t2);counts(&s,1);counts(&m,1);
    int moved=set_first?next:old;
    assert(m.result==moved&&query()==next);
    if(moved){assert(m.x==1&&m.y==-2);coords(1,-2);}
    else {assert(m.x==9876&&m.y==-9876);coords(0,0);}
    destroy_job(&s);destroy_job(&m);
    printf("ORDER,%d,%d,%d,%d,%d\n",old,next,set_first,moved,next);
}
enum { SYNC_ROUNDS=32768,FIXED_MOVES=20000,MIXED_ROUNDS=32768 };
static pthread_barrier_t barrier;
static void rendezvous(void){int r=pthread_barrier_wait(&barrier);assert(r==0||r==PTHREAD_BARRIER_SERIAL_THREAD);}
static int round_arg(unsigned i){static const int vals[]={0,1,0,-1,0,INT_MAX,0,INT_MIN};return vals[i%8];}
static void *sync_reader(void *unused) {
    (void)unused;
    for(unsigned i=0;i<SYNC_ROUNDS;i++){rendezvous();assert(query()==(round_arg(i)!=0));rendezvous();}
    return NULL;
}
static void synchronized_rounds(void) {
    unsigned before=atomic_load(&log_count);
    assert(!pthread_barrier_init(&barrier,NULL,3));pthread_t a,b;
    assert(!pthread_create(&a,NULL,sync_reader,NULL)&&!pthread_create(&b,NULL,sync_reader,NULL));
    for(unsigned i=0;i<SYNC_ROUNDS;i++){opencore_glfw_set_grabbing(round_arg(i));rendezvous();rendezvous();}
    join(a);join(b);assert(!pthread_barrier_destroy(&barrier));assert(query()==1);
    assert(atomic_load(&log_count)-before==SYNC_ROUNDS);
    printf("SYNC,%u,%u,%u,1\n",(unsigned)SYNC_ROUNDS,2u*SYNC_ROUNDS,(unsigned)SYNC_ROUNDS);
}
typedef struct {unsigned rounds,success,refused;int fixed;} Stress;
static void *move_thread(void *arg) {
    Stress *s=arg;rendezvous();
    for(unsigned i=0;i<s->rounds;i++){
        double x=9876,y=-9876;int r=opencore_glfw_move_cursor(1,-2,&x,&y);
        if(r){s->success++;assert(r==1&&x==(double)s->success&&y==-(double)(2*s->success));}
        else {s->refused++;assert(x==9876&&y==-9876);if(s->fixed)abort();}
    }return NULL;
}
static void *query_thread(void *arg) {
    Stress *s=arg;rendezvous();
    for(unsigned i=0;i<s->rounds;i++){int r=query();if(s->fixed)assert(r==1);}
    return NULL;
}
static void *writer_thread(void *arg) {
    Stress *s=arg;rendezvous();
    for(unsigned i=0;i<s->rounds;i++)opencore_glfw_set_grabbing(round_arg(i));
    return NULL;
}
static void fixed_moves(void) {
    opencore_glfw_set_grabbing(1);opencore_glfw_set_cursor(0,0);Stress s={.rounds=FIXED_MOVES,.fixed=1};
    assert(!pthread_barrier_init(&barrier,NULL,3));pthread_t m,q1,q2;
    assert(!pthread_create(&m,NULL,move_thread,&s)&&!pthread_create(&q1,NULL,query_thread,&s)&&!pthread_create(&q2,NULL,query_thread,&s));
    join(m);join(q1);join(q2);assert(!pthread_barrier_destroy(&barrier));
    assert(s.success==FIXED_MOVES&&!s.refused);coords(FIXED_MOVES,-2*FIXED_MOVES);
    printf("FIXED,%u,%u,%u,%u,%d\n",(unsigned)FIXED_MOVES,2u*FIXED_MOVES,s.refused,s.success,-2*FIXED_MOVES);
}
static void mixed(void) {
    opencore_glfw_set_grabbing(0);opencore_glfw_set_cursor(0,0);Stress s={.rounds=MIXED_ROUNDS};
    unsigned before=atomic_load(&log_count);
    assert(!pthread_barrier_init(&barrier,NULL,3));pthread_t m,w,q;
    assert(!pthread_create(&m,NULL,move_thread,&s)&&!pthread_create(&w,NULL,writer_thread,&s)&&!pthread_create(&q,NULL,query_thread,&s));
    join(m);join(w);join(q);assert(!pthread_barrier_destroy(&barrier));
    assert(s.success+s.refused==MIXED_ROUNDS&&query()==1&&atomic_load(&log_count)-before==MIXED_ROUNDS);
    coords(s.success,-(double)(2*s.success));
    printf("MIXED,%u,%u,%u,%u,%u,%d,1\n",(unsigned)MIXED_ROUNDS,s.success,s.refused,(unsigned)MIXED_ROUNDS,s.success,-(int)(2*s.success));
}
#if OC_EXPECT_ATOMIC
static void two_writers(void){
    Stress s={.rounds=MIXED_ROUNDS/2};unsigned before=atomic_load(&log_count);
    assert(!pthread_barrier_init(&barrier,NULL,3));pthread_t w1,w2,q;
    assert(!pthread_create(&w1,NULL,writer_thread,&s)&&!pthread_create(&w2,NULL,writer_thread,&s)&&!pthread_create(&q,NULL,query_thread,&s));
    join(w1);join(w2);join(q);assert(!pthread_barrier_destroy(&barrier));
    assert(atomic_load(&log_count)-before==MIXED_ROUNDS&&query()==1);
    printf("C_TWO_WRITERS,%u,%u,1\n",(unsigned)MIXED_ROUNDS,(unsigned)(MIXED_ROUNDS/2));
}
#endif
int main(void){
    assert(sizeof(int)==4&&ATOMIC_INT_LOCK_FREE==2);
#if OC_EXPECT_ATOMIC
    assert(atomic_is_lock_free(&g_grabbing)&&sizeof(g_grabbing)==4);
#endif
    sequential();held_query(0);held_query(1);held_controls();
    for(int old=0;old<=1;old++){publish(old,!old,AFTER_LOCK);publish(old,!old,BEFORE_UNLOCK);}
    for(int old=0;old<=1;old++){lock_order(old,!old,1);lock_order(old,!old,0);}
    synchronized_rounds();fixed_moves();mixed();
#if OC_EXPECT_ATOMIC
    two_writers();
#endif
    printf("DIRECT_COMPLETE,%d,0\n",OC_EXPECT_ATOMIC);
    return 0;
}

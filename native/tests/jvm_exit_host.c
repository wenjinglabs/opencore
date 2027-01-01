/* Linux-only authored fixture. The VM and publication arrangement are fake;
 * the exit worker, retire path and JNI wrapper are the literal production C. */
#include <pthread.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>
#include <stdarg.h>
#include <errno.h>
#include <jni.h>

#define CK(x) do { if (!(x)) { dprintf(2,"FAIL:%d:%s\n",__LINE__,#x); _exit(99); } } while (0)
static int test_create(pthread_t *, const pthread_attr_t *, void *(*)(void *), void *);
static int test_wait(pthread_cond_t *, pthread_mutex_t *);
#define pthread_create test_create
#define pthread_cond_wait test_wait
#include "../jvm_launcher.c"
#undef pthread_create
#undef pthread_cond_wait

/* Unused by these fake-VM cases; link the actual surface bridge and existing
 * host platform stand-ins, not Android, EGL, or a second JNI implementation. */
void opencore_emit_log(const char *s) { (void)s; CK(0); }
void *opencore_egl_get_current_context(void) { return NULL; }
void opencore_egl_swap_buffers(void *ctx) { (void)ctx; CK(0); }

static void trace(const char *s) {
    char buf[128]; int n=snprintf(buf,sizeof buf,"%s\n",s);
    CK(n>0 && (size_t)n<sizeof buf && write(1,buf,(size_t)n)==n);
}
static pthread_mutex_t Q=PTHREAD_MUTEX_INITIALIZER;
static pthread_cond_t C=PTHREAD_COND_INITIALIZER;
static void set(int *p,int v,const char *row) {
    CK(!pthread_mutex_lock(&Q)); *p=v; if(row)trace(row);
    CK(!pthread_cond_broadcast(&C)); CK(!pthread_mutex_unlock(&Q));
}
static void inc(int *p,const char *row) {
    CK(!pthread_mutex_lock(&Q)); ++*p; if(row)trace(row);
    CK(!pthread_cond_broadcast(&C)); CK(!pthread_mutex_unlock(&Q));
}
static void until(int *p,int n) {
    CK(!pthread_mutex_lock(&Q)); while(*p<n)CK(!pthread_cond_wait(&C,&Q));
    CK(!pthread_mutex_unlock(&Q));
}
static int get(int *p) {
    CK(!pthread_mutex_lock(&Q)); int v=*p; CK(!pthread_mutex_unlock(&Q)); return v;
}
static int creates,waits,attach_enter,attach_allow,attach_fail,attached;
static int lookup_allow,destroy_enter,destroy_return;
struct Slot { void *(*fn)(void *); void *arg; int held,go,done; };
static struct Slot slots[2];
static void *trampoline(void *p) {
    struct Slot *s=p; inc(&s->held,"WORKER_HELD"); until(&s->go,1);
    trace("WORKER_RUN"); s->fn(s->arg); inc(&s->done,"WORKER_RETURN"); return NULL;
}
static int test_create(pthread_t *t,const pthread_attr_t *a,void *(*fn)(void *),void *arg) {
    if(fn!=exit_jvm_thread)return pthread_create(t,a,fn,arg);
    CK(!pthread_mutex_lock(&Q)); CK(creates<2);
    struct Slot *s=&slots[creates++]; s->fn=fn; s->arg=arg; trace("CREATE_OK");
    CK(!pthread_mutex_unlock(&Q)); return pthread_create(t,a,trampoline,s);
}
static int test_wait(pthread_cond_t *c,pthread_mutex_t *m) {
    CK(c==&g_exit_cond && m==&g_game_vm_lock); inc(&waits,"RETIRE_WAIT");
    return pthread_cond_wait(c,m);
}
static void spurious(void) {
    CK(!pthread_mutex_lock(&g_game_vm_lock));
    CK(g_game_vm && g_exit_phase==EXIT_ATTACHING);
    trace("SPURIOUS"); CK(!pthread_cond_broadcast(&g_exit_cond));
    CK(!pthread_mutex_unlock(&g_game_vm_lock));
}

/* Use the official Android NDK C JNI table signatures; never the desktop
 * JDK's incompatible AttachCurrentThread parameter type. */
typedef __typeof__(**(JavaVM *)0) VmTable;
typedef __typeof__(**(JNIEnv *)0) EnvTable;
static const VmTable vm_table;
static const EnvTable env_table;
static JavaVM fake_vm=&vm_table;
static JNIEnv fake_env=&env_table;
static int class_token,method_token;
static jint JNICALL attach(JavaVM *vm,JNIEnv **env,void *arg) {
    CK(vm==&fake_vm && env && arg==NULL);
    inc(&attach_enter,"ATTACH_ENTER"); until(&attach_allow,1);
    if(get(&attach_fail)){*env=NULL;trace("ATTACH_FAIL");return JNI_ERR;}
    *env=&fake_env; inc(&attached,"ATTACH_OK"); return JNI_OK;
}
static jint JNICALL destroy(JavaVM *vm) {
    CK(vm==&fake_vm); CK(!pthread_mutex_lock(&g_game_vm_lock));
    CK(g_game_vm==NULL && g_exit_phase==EXIT_NONE);
    CK(!pthread_mutex_unlock(&g_game_vm_lock));
    inc(&destroy_enter,"DESTROY_ENTER");
    /* Model the JNI contract that DestroyJavaVM waits for non-daemon attach;
     * not a real JVM lifetime test. Only terminal process exit ends this wait. */
    CK(!pthread_mutex_lock(&Q)); while(attached)CK(!pthread_cond_wait(&C,&Q));
    CK(!pthread_mutex_unlock(&Q)); inc(&destroy_return,"DESTROY_RETURN"); return JNI_OK;
}
static jclass JNICALL find(JNIEnv *env,const char *name) {
    CK(env==&fake_env && !strcmp(name,"java/lang/System")); until(&lookup_allow,1);
    trace("FIND_SYSTEM"); return (jclass)(void *)&class_token;
}
static jmethodID JNICALL method(JNIEnv *env,jclass cls,const char *name,const char *sig) {
    CK(env==&fake_env && cls==(jclass)(void *)&class_token && !strcmp(name,"exit") && !strcmp(sig,"(I)V"));
    trace("FIND_EXIT"); return (jmethodID)(void *)&method_token;
}
static void JNICALL call(JNIEnv *env,jclass cls,jmethodID mid,...) {
    CK(env==&fake_env && cls==(jclass)(void *)&class_token && mid==(jmethodID)(void *)&method_token);
    va_list a; va_start(a,mid); int code=va_arg(a,int); va_end(a); CK(code==0);
    trace("CALL_EXIT_0"); trace("FALLBACK_RETURN"); /* actual C _exit follows */
}
static const VmTable vm_table={.DestroyJavaVM=destroy,.AttachCurrentThread=attach};
static const EnvTable env_table={.FindClass=find,.GetStaticMethodID=method,.CallStaticVoidMethod=call};
static int pending_checks;
static jboolean JNICALL pending(JNIEnv *env) { (void)env; ++pending_checks; return JNI_TRUE; }
static const EnvTable art_table={.ExceptionCheck=pending};
static JNIEnv art=&art_table;

#define REQ() Java_io_opencore_core_Native_nativeRequestExitJvm(NULL,NULL)
#define FORCE() Java_io_opencore_core_Native_nativeKillJvm(NULL,NULL)
#define LAUNCH(e) Java_io_opencore_core_Native_nativeLaunchJvm(e,NULL,NULL,NULL,NULL,NULL,NULL,NULL)
static void inactive(uintptr_t generation) {
    CK(!pthread_mutex_lock(&g_game_vm_lock));
    CK(g_game_generation==generation && !g_game_launch_active && !g_game_vm && !g_exit_requested && g_exit_phase==EXIT_NONE);
    CK(!pthread_mutex_unlock(&g_game_vm_lock));
}
static void publish_fake(void) {
    /* Arrange a fake new owner, including deliberately reusing the VM pointer.
     * This is not the production JNI_CreateJavaVM or publication path. */
    CK(!pthread_mutex_lock(&g_game_vm_lock));
    CK(!g_game_launch_active && !g_game_vm && !g_exit_requested && g_exit_phase==EXIT_NONE && g_game_generation<UINTPTR_MAX);
    ++g_game_generation; g_game_launch_active=1; g_game_vm=&fake_vm;
    CK(!pthread_mutex_unlock(&g_game_vm_lock)); trace("PUBLISHED");
    CK(LAUNCH(NULL)==-1); /* actual public active-owner admission refusal */
}
static void *retire_owner(void *unused) {
    (void)unused; trace("RETIRE"); retire_game_vm(&fake_vm);
    CK((*fake_vm).DestroyJavaVM(&fake_vm)==JNI_OK);
    /* Arrange fake wrapper completion after modeled owner return. */
    CK(!pthread_mutex_lock(&g_game_vm_lock));
    CK(g_game_vm==NULL && g_exit_phase==EXIT_NONE); g_game_launch_active=0; g_exit_requested=0;
    CK(!pthread_mutex_unlock(&g_game_vm_lock)); trace("OWNER_RETURN"); return NULL;
}
static void schedule(int slot) {
    REQ(); until(&slots[slot].held,1);
    CK(!pthread_mutex_lock(&g_game_vm_lock));
    CK(g_exit_phase==EXIT_SCHEDULED && (uintptr_t)slots[slot].arg==g_game_generation);
    CK(!pthread_mutex_unlock(&g_game_vm_lock));
}
static void release_slot(int slot) { set(&slots[slot].go,1,"ALLOW_WORKER"); }
static void permit_attach(void) { set(&attach_allow,1,"ALLOW_ATTACH"); }
static void permit_exit(void) { set(&lookup_allow,1,"ALLOW_LOOKUP"); }
#define MODE(x) (!strcmp(mode,x))
int main(int argc,char **argv) {
    CK(argc==2); alarm(5); const char *mode=argv[1];
    if(MODE("admission")) {
        REQ(); CK(LAUNCH(&art)==-1 && pending_checks==1); inactive(1); trace("ADMISSION_RESET");
        CK(!pthread_mutex_lock(&g_game_vm_lock)); g_game_generation=UINTPTR_MAX-1; CK(!pthread_mutex_unlock(&g_game_vm_lock));
        CK(LAUNCH(&art)==-1 && pending_checks==2); inactive(UINTPTR_MAX);
        CK(LAUNCH(NULL)==-1); inactive(UINTPTR_MAX); trace("GENERATION_MAX");
        FORCE(); trace("IDLE_ALIVE"); return 42;
    }
    if(MODE("stale") || MODE("old-generation")) {
        publish_fake(); schedule(0); retire_owner(NULL); inactive(1);
        if(MODE("old-generation")) {
            publish_fake(); schedule(1); CK(get(&creates)==2);
            release_slot(0); until(&slots[0].done,1); CK(get(&attach_enter)==0);
            CK(!pthread_mutex_lock(&g_game_vm_lock));
            CK(g_game_generation==2 && g_game_vm==&fake_vm && g_exit_phase==EXIT_SCHEDULED);
            CK(!pthread_mutex_unlock(&g_game_vm_lock)); trace("OLD_GENERATION_SAFE");
            retire_owner(NULL); inactive(2); release_slot(1); until(&slots[1].done,1);
            CK(get(&attach_enter)==0); trace("GENERATION_SAFE"); return 42;
        }
        release_slot(0); until(&slots[0].done,1); CK(get(&attach_enter)==0);
        FORCE(); trace("STALE_SAFE"); return 42;
    }
    if(MODE("lease-success") || MODE("attach-fail") || MODE("force-attaching") || MODE("force-attached")) {
        publish_fake(); schedule(0); REQ(); REQ(); CK(get(&creates)==1); trace("SCHEDULED_DUP_OK");
        if(MODE("attach-fail"))set(&attach_fail,1,NULL);
        release_slot(0); until(&attach_enter,1); REQ(); REQ(); CK(get(&creates)==1); trace("ATTACHING_DUP_OK");
        if(MODE("force-attached")) {
            permit_attach(); CK(!pthread_mutex_lock(&g_game_vm_lock));
            while(g_exit_phase==EXIT_ATTACHING)CK(!pthread_cond_wait(&g_exit_cond,&g_game_vm_lock));
            CK(g_exit_phase==EXIT_ATTACHED && g_game_vm==&fake_vm); CK(!pthread_mutex_unlock(&g_game_vm_lock));
            REQ(); REQ(); CK(get(&creates)==1); trace("ATTACHED_DUP_OK");
        }
        pthread_t owner; CK(!pthread_create(&owner,NULL,retire_owner,NULL));
        if(!MODE("force-attached")) {
            until(&waits,1); spurious(); until(&waits,2); CK(get(&destroy_enter)==0); trace("STILL_WAITING");
            if(MODE("force-attaching")){trace("FORCE");FORCE();CK(0);}
            permit_attach(); if(MODE("attach-fail")){for(;;)pause();}
        }
        until(&destroy_enter,1); CK(get(&destroy_return)==0); trace("DESTROY_WAITING");
        if(MODE("force-attached")){trace("FORCE");FORCE();CK(0);}
        permit_exit(); for(;;)pause();
    }
    CK(0); return 99;
}

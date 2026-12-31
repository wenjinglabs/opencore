// SPDX-License-Identifier: Apache-2.0
#include <jni.h>
#include <stdint.h>
#include <stdlib.h>
#include <stddef.h>
#define SAVE_LIMIT 65536
extern int32_t voxel_surface_created(void);
extern void voxel_resize(int32_t w,int32_t h);
extern int32_t voxel_frame(float dt,float strafe,float forward,float lx,float ly,uint32_t actions);
extern size_t voxel_save(uint8_t *dst,size_t cap);
extern int32_t voxel_load(const uint8_t *src,size_t len);
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeSurfaceCreated(JNIEnv *e,jclass c){
    (void)e;(void)c;return voxel_surface_created()!=0?JNI_TRUE:JNI_FALSE;
}
JNIEXPORT void JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeResize(JNIEnv *e,jclass c,jint w,jint h){
    (void)e;(void)c;voxel_resize(w,h);
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeFrame(JNIEnv *e,jclass c,jfloat dt,jfloat strafe,jfloat forward,jfloat x,jfloat y,jint actions){
    (void)e;(void)c;return voxel_frame(dt,strafe,forward,x,y,(uint32_t)actions);
}
JNIEXPORT jbyteArray JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeSave(JNIEnv *e,jclass c){
    (void)c;uint8_t *buf=malloc(SAVE_LIMIT);if(!buf)return NULL;
    size_t n=voxel_save(buf,SAVE_LIMIT);if(n==0||n>SAVE_LIMIT){free(buf);return NULL;}
    jbyteArray a=(*e)->NewByteArray(e,(jsize)n);
    if(a)(*e)->SetByteArrayRegion(e,a,0,(jsize)n,(const jbyte*)buf);
    free(buf);return (*e)->ExceptionCheck(e)?NULL:a;
}
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeLoad(JNIEnv *e,jclass c,jbyteArray a){
    (void)c;if(!a)return JNI_FALSE;jsize n=(*e)->GetArrayLength(e,a);
    if(n<=0||n>SAVE_LIMIT)return JNI_FALSE;
    uint8_t *buf=malloc((size_t)n);if(!buf)return JNI_FALSE;
    (*e)->GetByteArrayRegion(e,a,0,n,(jbyte*)buf);
    int32_t ok=0;if(!(*e)->ExceptionCheck(e))ok=voxel_load(buf,(size_t)n);
    free(buf);return ok?JNI_TRUE:JNI_FALSE;
}
extern int32_t voxel_stats(int64_t *dst,size_t count);
JNIEXPORT jlongArray JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeStats(JNIEnv *e,jclass c){
    (void)c;int64_t values[5];if(!voxel_stats(values,5))return NULL;
    jlong out[5];for(size_t i=0;i<5;i++)out[i]=(jlong)values[i];
    jlongArray a=(*e)->NewLongArray(e,5);
    if(a)(*e)->SetLongArrayRegion(e,a,0,5,out);
    return (*e)->ExceptionCheck(e)?NULL:a;
}
extern int32_t voxel_set_packed(int32_t enabled);
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeSetPacked(JNIEnv *e,jclass c,jboolean enabled){
    (void)e;(void)c;return voxel_set_packed(enabled==JNI_TRUE?1:0)?JNI_TRUE:JNI_FALSE;
}

// Read-only typed inspection; exact bounded MCSR and fixed int report.
// No heap sized from Java input, no pinned Java array, no game-world mutation.
#define TYPED_SECTION_BYTES 4120
#define TYPED_REPORT_COUNT 92
extern int32_t voxel_inspect_typed_section(const uint8_t *src,size_t len,int32_t *dst,size_t count);
JNIEXPORT jintArray JNICALL Java_io_opencore_voxelpreview_TypedSectionInspector_nativeInspectTypedSection
    (JNIEnv *e,jclass c,jbyteArray section){
    (void)c;
    uint8_t input[TYPED_SECTION_BYTES];
    int32_t values[TYPED_REPORT_COUNT];
    const uint8_t *src=NULL;
    jsize n=section?(*e)->GetArrayLength(e,section):0;
    if((*e)->ExceptionCheck(e))return NULL;
    if(n==TYPED_SECTION_BYTES){
        (*e)->GetByteArrayRegion(e,section,0,n,(jbyte*)input);
        if((*e)->ExceptionCheck(e))return NULL;
        src=input;
    }
    // Wrong length is handled by Rust before any src dereference.
    if(!voxel_inspect_typed_section(src,(size_t)n,values,TYPED_REPORT_COUNT))return NULL;
    jint out[TYPED_REPORT_COUNT];
    for(size_t i=0;i<TYPED_REPORT_COUNT;i++)out[i]=(jint)values[i];
    jintArray result=(*e)->NewIntArray(e,TYPED_REPORT_COUNT);
    if(result)(*e)->SetIntArrayRegion(e,result,0,TYPED_REPORT_COUNT,out);
    return (*e)->ExceptionCheck(e)?NULL:result;
}

// One independent view-only typed geometry scene. Exact fixed stack input,
// no Java pointer survives JNI, no save/game APIs. GL thread entry points.
extern int32_t voxel_typed_viewer_create(const uint8_t *src,size_t len);
extern void voxel_typed_viewer_resize(int32_t w,int32_t h);
extern int32_t voxel_typed_viewer_draw(float yaw,float pitch,float zoom);
extern void voxel_typed_viewer_release(void);
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeViewerCreate
    (JNIEnv *e,jclass c,jbyteArray section){
    (void)c;
    uint8_t input[TYPED_SECTION_BYTES];
    const uint8_t *src=NULL;
    jsize n=section?(*e)->GetArrayLength(e,section):0;
    if((*e)->ExceptionCheck(e))return 26; // pending JVM exception; no new JNI work
    if(n==TYPED_SECTION_BYTES){
        (*e)->GetByteArrayRegion(e,section,0,n,(jbyte*)input);
        if((*e)->ExceptionCheck(e))return 26;
        src=input;
    }
    // Wrong length rejected before any pointer access/allocation.
    return (jint)voxel_typed_viewer_create(src,(size_t)n);
}
JNIEXPORT void JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeViewerResize
    (JNIEnv *e,jclass c,jint w,jint h){
    (void)e;(void)c;voxel_typed_viewer_resize(w,h);
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeViewerDraw
    (JNIEnv *e,jclass c,jfloat yaw,jfloat pitch,jfloat zoom){
    (void)e;(void)c;return (jint)voxel_typed_viewer_draw(yaw,pitch,zoom);
}
JNIEXPORT void JNICALL Java_io_opencore_voxelpreview_TypedSectionViewerActivity_nativeViewerRelease
    (JNIEnv *e,jclass c){
    (void)e;(void)c;voxel_typed_viewer_release();
}

// Read one bounded NMOD1 document as local declarative metadata only.
// No external code, file paths, plugin loader or gameplay state.
#define NMOD_LIMIT 65536
#define NMOD_REPORT_LIMIT 863
#define NMOD_REPORT_MIN 94
extern size_t voxel_inspect_native_mod(const uint8_t *src,size_t len,uint8_t *dst,size_t cap);
JNIEXPORT jbyteArray JNICALL Java_io_opencore_voxelpreview_NativeModInspector_nativeInspectNativeMod
    (JNIEnv *e,jclass c,jbyteArray data){
    (void)c;
    uint8_t report[NMOD_REPORT_LIMIT];
    uint8_t *input=NULL;
    jsize n=data?(*e)->GetArrayLength(e,data):0;
    if((*e)->ExceptionCheck(e))return NULL;
    if(n>0&&n<=NMOD_LIMIT){
        input=malloc((size_t)n);
        // If allocation fails, Rust returns an internal diagnostic without reading.
        if(input){
            (*e)->GetByteArrayRegion(e,data,0,n,(jbyte*)input);
            if((*e)->ExceptionCheck(e)){free(input);return NULL;}
        }
    }
    size_t size=voxel_inspect_native_mod(input,(size_t)n,report,sizeof(report));
    free(input);
    if(size<NMOD_REPORT_MIN||size>NMOD_REPORT_LIMIT)return NULL;
    jbyteArray result=(*e)->NewByteArray(e,(jsize)size);
    if(result)(*e)->SetByteArrayRegion(e,result,0,(jsize)size,(const jbyte*)report);
    return (*e)->ExceptionCheck(e)?NULL:result;
}

// Process-local original creative palette. No material ID is clamped, and
// selection itself never writes a world block or changes a saved payload.
extern int32_t voxel_set_material(int32_t id);
extern int32_t voxel_get_material(void);
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeSetMaterial
    (JNIEnv *e,jclass c,jint id){
    (void)e;(void)c;return voxel_set_material((int32_t)id)?JNI_TRUE:JNI_FALSE;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeGetMaterial
    (JNIEnv *e,jclass c){
    (void)e;(void)c;return (jint)voxel_get_material();
}

// Typed slot directory is always framework-supplied Context.filesDir; native
// opens a fixed private child, never a user-selected document or package path.
#define SLOT_PATH_LIMIT 4096
#define SLOT_LEGACY_BYTES 12304
extern int32_t voxel_list_typed_slots(const uint8_t *src,size_t len,int32_t *dst,size_t count);
extern int32_t voxel_create_typed_slot(const uint8_t *src,size_t len,int32_t slot,int32_t seed);
extern int32_t voxel_copy_legacy_slot(const uint8_t *src,size_t len,int32_t slot,const uint8_t *vxl,size_t vxl_len);
extern int32_t voxel_active_slot(void);
extern int32_t voxel_activate_slot(const uint8_t *src,size_t len,int32_t slot);
extern int32_t voxel_save_typed_slot(const uint8_t *src,size_t len,int32_t slot);
extern int32_t voxel_reload_typed_slot(const uint8_t *src,size_t len,int32_t slot);
typedef struct {const char *p;size_t n;} slot_path;
static slot_path slot_path_read(JNIEnv *e,jstring s){
    slot_path r={NULL,0};
    if(!s)return r;
    jsize n=(*e)->GetStringUTFLength(e,s);
    if((*e)->ExceptionCheck(e)||n<=0||n>SLOT_PATH_LIMIT)return r;
    r.p=(*e)->GetStringUTFChars(e,s,NULL);if(r.p)r.n=(size_t)n;
    return r;
}
static void slot_path_done(JNIEnv *e,jstring s,slot_path p){if(p.p)(*e)->ReleaseStringUTFChars(e,s,p.p);}
JNIEXPORT jintArray JNICALL Java_io_opencore_voxelpreview_LauncherActivity_nativeListTypedSlots
    (JNIEnv *e,jclass c,jstring dir){
    (void)c;slot_path p=slot_path_read(e,dir);
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return NULL;}
    int32_t values[3]={4,4,4};
    (void)voxel_list_typed_slots((const uint8_t*)p.p,p.n,values,3);
    slot_path_done(e,dir,p);
    jint out[3]={(jint)values[0],(jint)values[1],(jint)values[2]};
    jintArray a=(*e)->NewIntArray(e,3);if(a)(*e)->SetIntArrayRegion(e,a,0,3,out);
    return (*e)->ExceptionCheck(e)?NULL:a;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_LauncherActivity_nativeCreateTypedSlot
    (JNIEnv *e,jclass c,jstring dir,jint slot,jint seed){
    (void)c;slot_path p=slot_path_read(e,dir);
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 10;}
    int32_t r=voxel_create_typed_slot((const uint8_t*)p.p,p.n,slot,seed);
    slot_path_done(e,dir,p);return r;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_LauncherActivity_nativeCopyLegacySlot
    (JNIEnv *e,jclass c,jstring dir,jint slot,jbyteArray data){
    (void)c;slot_path p=slot_path_read(e,dir);
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 10;}
    uint8_t vxl[SLOT_LEGACY_BYTES];const uint8_t *src=NULL;
    jsize n=data?(*e)->GetArrayLength(e,data):0;
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 10;}
    if(n==SLOT_LEGACY_BYTES){
        (*e)->GetByteArrayRegion(e,data,0,n,(jbyte*)vxl);
        if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 10;}
        src=vxl;
    }
    int32_t r=voxel_copy_legacy_slot((const uint8_t*)p.p,p.n,slot,src,(size_t)n);
    slot_path_done(e,dir,p);return r;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeActiveSlot(JNIEnv *e,jclass c){
    (void)e;(void)c;return voxel_active_slot();
}
typedef int32_t (*slot_operation)(const uint8_t*,size_t,int32_t);
static jint slot_call(JNIEnv *e,jstring dir,jint slot,slot_operation operation){
    slot_path p=slot_path_read(e,dir);
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 10;}
    int32_t r=operation((const uint8_t*)p.p,p.n,slot);
    slot_path_done(e,dir,p);return r;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeActivateSlot
    (JNIEnv *e,jclass c,jstring dir,jint slot){(void)c;return slot_call(e,dir,slot,voxel_activate_slot);}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeSaveTypedSlot
    (JNIEnv *e,jclass c,jstring dir,jint slot){(void)c;return slot_call(e,dir,slot,voxel_save_typed_slot);}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeReloadTypedSlot
    (JNIEnv *e,jclass c,jstring dir,jint slot){(void)c;return slot_call(e,dir,slot,voxel_reload_typed_slot);}

// Fixed separate finite original crafting demo (external slot4).
extern int32_t voxel_finite_status(const uint8_t *src,size_t len);
extern int32_t voxel_create_finite_demo(const uint8_t *src,size_t len,int32_t seed);
extern int32_t voxel_finite_info(int32_t *dst,size_t count);
extern int32_t voxel_finite_select(int32_t id);
extern int32_t voxel_finite_craft(void);
extern int32_t voxel_finite_save(void);
extern int32_t voxel_finite_reload(int32_t confirmed);
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_LauncherActivity_nativeFiniteStatus(JNIEnv *e,jclass c,jstring dir){
    (void)c;slot_path p=slot_path_read(e,dir);
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 4;}
    int32_t r=voxel_finite_status((const uint8_t*)p.p,p.n);slot_path_done(e,dir,p);return r;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_LauncherActivity_nativeCreateFiniteDemo(JNIEnv *e,jclass c,jstring dir,jint seed){
    (void)c;slot_path p=slot_path_read(e,dir);
    if((*e)->ExceptionCheck(e)){slot_path_done(e,dir,p);return 10;}
    int32_t r=voxel_create_finite_demo((const uint8_t*)p.p,p.n,seed);slot_path_done(e,dir,p);return r;
}
JNIEXPORT jintArray JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeFiniteInfo(JNIEnv *e,jclass c){
    (void)c;int32_t values[6];if(!voxel_finite_info(values,6))return NULL;
    jint out[6];for(size_t i=0;i<6;i++)out[i]=(jint)values[i];
    jintArray a=(*e)->NewIntArray(e,6);
    if(a)(*e)->SetIntArrayRegion(e,a,0,6,out);
    return (*e)->ExceptionCheck(e)?NULL:a;
}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeFiniteSelect(JNIEnv *e,jclass c,jint id){(void)e;(void)c;return voxel_finite_select(id);}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeCraftFinite(JNIEnv *e,jclass c){(void)e;(void)c;return voxel_finite_craft();}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeSaveFiniteDemo(JNIEnv *e,jclass c){(void)e;(void)c;return voxel_finite_save();}
JNIEXPORT jint JNICALL Java_io_opencore_voxelpreview_MainActivity_nativeReloadFiniteDemo(JNIEnv *e,jclass c,jboolean confirmed){(void)e;(void)c;return voxel_finite_reload(confirmed==JNI_TRUE?1:0);}

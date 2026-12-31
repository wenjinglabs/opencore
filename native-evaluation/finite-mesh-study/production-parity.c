// SPDX-License-Identifier: Apache-2.0
// Host-only helper; never linked to the APK.
#include <jni.h>
#include <stdint.h>
#include <stddef.h>
extern void glReadPixels(int,int,int,int,unsigned,unsigned,void*);
extern unsigned glGetError(void);
JNIEXPORT jbyteArray JNICALL Java_io_opencore_voxelpreview_ProductionParity_readRGBA(JNIEnv* env,jclass clazz){
 (void)clazz;uint8_t rgba[160*120*4];
 glReadPixels(0,0,160,120,0x1908,0x1401,rgba);
 if(glGetError())return NULL;
 jbyteArray out=(*env)->NewByteArray(env,sizeof(rgba));
 if(out)(*env)->SetByteArrayRegion(env,out,0,sizeof(rgba),(const jbyte*)rgba);
 return (*env)->ExceptionCheck(env)?NULL:out;
}

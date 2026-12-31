// SPDX-License-Identifier: Apache-2.0
// Test-only forwarding interposer. Count actual GLES calls on a single
// explicitly scoped JNI draw thread. No skipped, reordered or changed call.
#include <jni.h>
#include <dlfcn.h>
#include <pthread.h>
#include <stdint.h>
#include <stddef.h>
#include <stdlib.h>
#include <string.h>
enum {BIND=0,SAME_BIND,DATA,DATA_BYTES,SAME_SIZE_SAME_BUFFER,SUB,SUB_BYTES,GENBUF,DELBUF,GENVAO,DELVAO,BINDVAO,DRAW,VERTS,FINISH,USE,OFFSET,MATRIX,ERRORS,CLEAR,DATA_STREAM,DATA_STATIC,NCOUNTS};
static _Thread_local struct {
 int active,known,prior_known;
 uint32_t array,prior_buffer;
 ptrdiff_t prior_size;
 jlong n[NCOUNTS];
} t;
#define LOAD(ret,name,args) typedef ret (*name##_fn) args; static name##_fn real_##name; static pthread_once_t once_##name=PTHREAD_ONCE_INIT; static void load_##name(void){void*p=dlsym(RTLD_NEXT,#name);if(!p)abort();_Static_assert(sizeof(real_##name)==sizeof(p),"function pointer size");memcpy(&real_##name,&p,sizeof(p));} 
#define REAL(name) do{if(pthread_once(&once_##name,load_##name)!=0)abort();}while(0)
LOAD(void,glBindBuffer,(unsigned,unsigned))
void glBindBuffer(unsigned target,unsigned buffer){REAL(glBindBuffer);if(t.active&&target==0x8892u){t.n[BIND]++;if(t.known&&t.array==buffer)t.n[SAME_BIND]++;t.array=buffer;t.known=1;}real_glBindBuffer(target,buffer);}
LOAD(void,glBufferData,(unsigned,ptrdiff_t,const void*,unsigned))
void glBufferData(unsigned target,ptrdiff_t size,const void*ptr,unsigned usage){REAL(glBufferData);if(t.active&&target==0x8892u){t.n[DATA]++;if(size>0){t.n[DATA_BYTES]+=size;if(t.known&&t.prior_known&&t.array==t.prior_buffer&&size==t.prior_size)t.n[SAME_SIZE_SAME_BUFFER]++;t.prior_known=t.known;t.prior_buffer=t.array;t.prior_size=size;}if(usage==0x88e0)t.n[DATA_STREAM]++;if(usage==0x88e4)t.n[DATA_STATIC]++;}real_glBufferData(target,size,ptr,usage);}
LOAD(void,glBufferSubData,(unsigned,ptrdiff_t,ptrdiff_t,const void*))
void glBufferSubData(unsigned target,ptrdiff_t offset,ptrdiff_t size,const void*ptr){REAL(glBufferSubData);if(t.active&&target==0x8892u){t.n[SUB]++;if(size>0)t.n[SUB_BYTES]+=size;}real_glBufferSubData(target,offset,size,ptr);}
LOAD(void,glGenBuffers,(int,unsigned*))
void glGenBuffers(int n,unsigned*p){REAL(glGenBuffers);if(t.active&&n>0)t.n[GENBUF]+=n;real_glGenBuffers(n,p);}
LOAD(void,glDeleteBuffers,(int,const unsigned*))
void glDeleteBuffers(int n,const unsigned*p){REAL(glDeleteBuffers);if(t.active&&n>0){t.n[DELBUF]+=n;for(int i=0;i<n;i++)if(t.known&&p[i]==t.array)t.known=0;for(int i=0;i<n;i++)if(t.prior_known&&p[i]==t.prior_buffer)t.prior_known=0;}real_glDeleteBuffers(n,p);}
LOAD(void,glGenVertexArrays,(int,unsigned*))
void glGenVertexArrays(int n,unsigned*p){REAL(glGenVertexArrays);if(t.active&&n>0)t.n[GENVAO]+=n;real_glGenVertexArrays(n,p);}
LOAD(void,glDeleteVertexArrays,(int,const unsigned*))
void glDeleteVertexArrays(int n,const unsigned*p){REAL(glDeleteVertexArrays);if(t.active&&n>0)t.n[DELVAO]+=n;real_glDeleteVertexArrays(n,p);}
LOAD(void,glBindVertexArray,(unsigned))
void glBindVertexArray(unsigned n){REAL(glBindVertexArray);if(t.active)t.n[BINDVAO]++;real_glBindVertexArray(n);}
LOAD(void,glDrawArrays,(unsigned,int,int))
void glDrawArrays(unsigned m,int first,int n){REAL(glDrawArrays);if(t.active){t.n[DRAW]++;if(n>0)t.n[VERTS]+=n;}real_glDrawArrays(m,first,n);}
LOAD(void,glFinish,(void))
void glFinish(void){REAL(glFinish);if(t.active)t.n[FINISH]++;real_glFinish();}
LOAD(void,glUseProgram,(unsigned))
void glUseProgram(unsigned p){REAL(glUseProgram);if(t.active)t.n[USE]++;real_glUseProgram(p);}
LOAD(void,glUniform3f,(int,float,float,float))
void glUniform3f(int l,float x,float y,float z){REAL(glUniform3f);if(t.active)t.n[OFFSET]++;real_glUniform3f(l,x,y,z);}
LOAD(void,glUniformMatrix4fv,(int,int,unsigned char,const float*))
void glUniformMatrix4fv(int l,int c,unsigned char tr,const float*p){REAL(glUniformMatrix4fv);if(t.active)t.n[MATRIX]++;real_glUniformMatrix4fv(l,c,tr,p);}
LOAD(unsigned,glGetError,(void))
unsigned glGetError(void){REAL(glGetError);if(t.active)t.n[ERRORS]++;return real_glGetError();}
LOAD(void,glClear,(unsigned))
void glClear(unsigned m){REAL(glClear);if(t.active)t.n[CLEAR]++;real_glClear(m);}
JNIEXPORT jboolean JNICALL Java_io_opencore_voxelpreview_RenderTrace_start(JNIEnv*e,jclass c){(void)e;(void)c;if(t.active)return JNI_FALSE;memset(&t,0,sizeof(t));t.active=1;return JNI_TRUE;}
JNIEXPORT jlongArray JNICALL Java_io_opencore_voxelpreview_RenderTrace_stop(JNIEnv*e,jclass c){(void)c;if(!t.active)return NULL;t.active=0;jlongArray a=(*e)->NewLongArray(e,NCOUNTS);if(a)(*e)->SetLongArrayRegion(e,a,0,NCOUNTS,t.n);return a;}

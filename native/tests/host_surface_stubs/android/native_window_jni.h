#ifndef OPENCORE_HOST_TEST_NATIVE_WINDOW_JNI_H
#define OPENCORE_HOST_TEST_NATIVE_WINDOW_JNI_H
#include <jni.h>
#include "native_window.h"
ANativeWindow *ANativeWindow_fromSurface(JNIEnv *env, jobject surface);
#endif

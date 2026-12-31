#ifndef OC_STATS_TEST_WINDOW_H
#define OC_STATS_TEST_WINDOW_H
#include <stdint.h>
typedef struct ANativeWindow{int refs;int32_t width,height;}ANativeWindow;
int32_t ANativeWindow_setBuffersGeometry(ANativeWindow*,int32_t,int32_t,int32_t);
#endif

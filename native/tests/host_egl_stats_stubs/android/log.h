#ifndef OC_STATS_TEST_LOG_H
#define OC_STATS_TEST_LOG_H
#define ANDROID_LOG_DEBUG 3
#define ANDROID_LOG_INFO 4
#define ANDROID_LOG_WARN 5
#define ANDROID_LOG_ERROR 6
int __android_log_print(int priority,const char *tag,const char *fmt,...);
#endif

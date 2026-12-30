#ifndef OPENCORE_HOST_TEST_LOG_H
#define OPENCORE_HOST_TEST_LOG_H
#define ANDROID_LOG_INFO 4
#define ANDROID_LOG_WARN 5
int __android_log_print(int priority, const char *tag, const char *format, ...);
#endif

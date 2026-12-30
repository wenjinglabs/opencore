#ifndef OPENCORE_HOST_TEST_PTHREAD_COMPAT_H
#define OPENCORE_HOST_TEST_PTHREAD_COMPAT_H
/* Android initializes this condition variable to CLOCK_MONOTONIC. On glibc
 * use an explicit monotonic clock for the same actual pthread wait semantics.
 * The wrapper also exposes wait entry to coordinate a deterministic wake test. */
#include <pthread.h>
#include <time.h>
#include <stdatomic.h>
extern _Atomic unsigned oc_test_wait_calls;
#define PTHREAD_COND_INITIALIZER_MONOTONIC_NP PTHREAD_COND_INITIALIZER
int oc_test_cond_timedwait(pthread_cond_t *, pthread_mutex_t *, const struct timespec *);
#define pthread_cond_timedwait oc_test_cond_timedwait
#endif

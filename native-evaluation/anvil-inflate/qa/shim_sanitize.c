/* Native shim contract exercise with authored data. Compile with ASan/UBSan.
 * No game bytes or third-party music; no raw output. */
#include "../src/zlib_shim.h"
#include <assert.h>
#include <stdio.h>
#include <stdint.h>
#include <string.h>
#include <zlib.h>

int main(void) {
    uint8_t input[4096]; memset(input, 0x2a, sizeof input);
    uint8_t compressed[8192]; uLongf len = sizeof compressed;
    assert(compress2(compressed,&len,input,sizeof input,Z_BEST_SPEED)==Z_OK);
    void *s=NULL; size_t made=0,total=0; uint8_t out[257];
    assert(ai_open(2,compressed,len,sizeof input,&s)==AI_OPEN_OK&&s);
    int rc;
    do {
        size_t rem=sizeof input-total, cap=rem+1<sizeof out?rem+1:sizeof out;
        rc=ai_step(s,out,cap,&made);
        assert(rc==AI_MORE||rc==AI_DONE);assert(made<=cap&&total+made<=sizeof input);
        for(size_t i=0;i<made;i++)assert(out[i]==0x2a);
        total+=made;
    } while(rc==AI_MORE);
    assert(total==sizeof input);ai_close(s);
    assert(ai_open(2,compressed,len,sizeof input-1,&s)==AI_OPEN_OK);
    total=0;
    do {
        size_t rem=sizeof input-1-total, cap=rem+1<sizeof out?rem+1:sizeof out;
        rc=ai_step(s,out,cap,&made);if(rc==AI_MORE)total+=made;
    }while(rc==AI_MORE);
    assert(rc==AI_OUTPUT_LIMIT&&made==0);ai_close(s);
    compressed[len]=0;
    assert(ai_open(2,compressed,len+1,sizeof input,&s)==AI_OPEN_OK);
    total=0;
    do {size_t rem=sizeof input-total,cap=rem+1<sizeof out?rem+1:sizeof out;rc=ai_step(s,out,cap,&made);if(rc==AI_MORE)total+=made;}while(rc==AI_MORE);
    assert(rc==AI_TRAILING&&made==0);ai_close(s);
    assert(ai_open(9,compressed,len,10,&s)==AI_UNSUPPORTED&&s==NULL);
    assert(ai_open(2,NULL,0,10,&s)==AI_BAD_INPUT&&s==NULL);
    assert(ai_open(2,compressed,len,AI_MAX_OUTPUT+1,&s)==AI_OUTPUT_LIMIT&&s==NULL);
    assert(ai_open(2,compressed,len,10,&s)==AI_OPEN_OK);
    assert(ai_step(s,out,12,&made)==AI_BAD_ARGUMENT&&made==0);ai_close(s);
    ai_close(NULL);puts("bounded zlib shim sanitizer contract passed");return 0;
}

#include <stdint.h>
void *kds_new(void *layer);
char *kds_draw(void *renderer,const char *frame,uint32_t width,uint32_t height,float scale);
int32_t kds_hit(void *renderer,float x,float y);
int32_t kds_type(const char *name);
void kds_free(char *labels);
void kds_drop(void *renderer);

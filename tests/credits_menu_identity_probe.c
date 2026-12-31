/* Exercise the exact native-menu load route using synthetic bytes and a mock
 * digest outcome. No real menu asset is read or copied into the test. */
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include "modern_credit_team.h"
typedef int64_t Sint64;
typedef struct {int w,h;} SDL_Surface;
typedef struct {bool memory;} SDL_IOStream;
static bool wrong_size,wrong_digest,wrong_dimensions,short_read,close_failure,decode_failure,missing;
static unsigned fallback,decoded,freed,closed,allocs;
static void* last_bytes;
static SDL_IOStream* SDL_IOFromFile(const char* path,const char* mode){assert(!strcmp(path,"modern-ui/main-menu.png")&&!strcmp(mode,"rb"));return missing?NULL:calloc(1,sizeof(SDL_IOStream));}
static Sint64 SDL_GetIOSize(SDL_IOStream* io){assert(io&&!io->memory);return CREDIT_TEAM_MENU_BYTES-(wrong_size?1:0);}
static void* SDL_malloc(size_t size){assert(size==CREDIT_TEAM_MENU_BYTES);allocs++;return malloc(size);}
static void SDL_free(void* data){if(data){freed++;free(data);}}
static size_t SDL_ReadIO(SDL_IOStream* io,void* data,size_t n){assert(io&&!io->memory&&n==CREDIT_TEAM_MENU_BYTES);memset(data,0x21,n);last_bytes=data;return n-(short_read?1:0);}
static unsigned hex(char c){return c<='9'?c-'0':c-'a'+10;}
static void rw_sha256(const void* data,size_t n,uint8_t digest[32]){assert(data==last_bytes&&n==CREDIT_TEAM_MENU_BYTES);for(int i=0;i<32;i++)digest[i]=(uint8_t)(hex(CREDIT_TEAM_MENU_SHA256[2*i])*16+hex(CREDIT_TEAM_MENU_SHA256[2*i+1]));if(wrong_digest)digest[31]^=1;}
static SDL_IOStream* SDL_IOFromConstMem(const void* data,size_t n){assert(data==last_bytes&&n==CREDIT_TEAM_MENU_BYTES);SDL_IOStream* io=calloc(1,sizeof(*io));io->memory=true;return io;}
static bool SDL_CloseIO(SDL_IOStream* io){assert(io);bool result=io->memory||!close_failure;closed++;free(io);return result;}
static SDL_Surface* SDL_LoadPNG_IO(SDL_IOStream* io,bool closeio){assert(io&&io->memory&&closeio);SDL_CloseIO(io);decoded++;if(decode_failure)return NULL;SDL_Surface* s=malloc(sizeof(*s));*s=(SDL_Surface){1672+(wrong_dimensions?1:0),941};return s;}
static SDL_Surface* SDL_LoadPNG(const char* path){assert(!strcmp(path,"modern-ui/main-menu.png"));fallback++;SDL_Surface* s=malloc(sizeof(*s));*s=(SDL_Surface){1672,941};return s;}
static void SDL_DestroySurface(SDL_Surface* s){free(s);}
#include "menu_identity_source.inc"
int main(void){
    const char* path="modern-ui/main-menu.png";
    for(int test=0;test<8;test++){
        wrong_size=test==1;wrong_digest=test==2;wrong_dimensions=test==3;short_read=test==4;
        close_failure=test==5;decode_failure=test==6;missing=test==7;
        fallback=decoded=freed=closed=allocs=0;
        SDL_Surface* current=credit_load_main_menu(path);assert(current);SDL_DestroySurface(current);
        assert(credit_team_menu_admitted==(test==0));assert(fallback==(test!=0));assert(allocs==freed);
        assert(decoded==(test==0||test==3||test==5||test==6));
        assert(closed==(missing?0:1+decoded));
        if(wrong_size||missing)assert(allocs==0);
    }
    puts("PASS exact native-menu loader route; modified same-sized input, wrong dimensions, missing/short/failed decode/close all preserve ordinary fallback and omit optional page (synthetic digest boundary)");
}

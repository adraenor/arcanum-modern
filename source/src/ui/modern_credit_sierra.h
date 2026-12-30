/* Native lettering of the factual verified label SIERRA™. This is not a
 * reconstruction or an image-derived mask of the original trademark artwork. */
#ifndef MODERN_CREDIT_SIERRA_H
#define MODERN_CREDIT_SIERRA_H
#include <stdint.h>
#include <stdlib.h>
#include <math.h>
/* modern_ui.c already emits the STB implementation. Do not include it twice. */
#ifndef __STB_INCLUDE_STB_TRUETYPE_H__
#include "../../third_party/stb/stb_truetype.h"
#endif
static uint32_t* credit_sierra_pixels(const unsigned char* data,int* width,int* height)
{
    static const int label[]={'S','I','E','R','R','A',0x2122};
    *width=*height=0;
    if(!data)return NULL;
    stbtt_fontinfo font={0};int offset=stbtt_GetFontOffsetForIndex(data,0);
    if(offset<0||!stbtt_InitFont(&font,data,offset))return NULL;
    float scale=stbtt_ScaleForPixelHeight(&font,96),pen=0;
    int left=0,right=0,top=0,bottom=0;
    for(size_t i=0;i<sizeof(label)/sizeof(label[0]);i++){
        int glyph=stbtt_FindGlyphIndex(&font,label[i]);
        if(!glyph||stbtt_IsGlyphEmpty(&font,glyph))return NULL;
        int x0,y0,x1,y1,advance,bearing;
        stbtt_GetCodepointBitmapBox(&font,label[i],scale,scale,&x0,&y0,&x1,&y1);
        int x=(int)roundf(pen);
        if(x+x0<left)left=x+x0;
        if(x+x1>right)right=x+x1;
        if(y0<top)top=y0;
        if(y1>bottom)bottom=y1;
        stbtt_GetCodepointHMetrics(&font,label[i],&advance,&bearing);
        pen+=advance*scale;
    }
    int w=right-left+4,h=bottom-top+4;
    if(w<=4||h<=4||w>1024||h>256)return NULL;
    uint32_t* pixels=calloc((size_t)w*h,sizeof(*pixels));
    if(!pixels)return NULL;
    pen=0;
    for(size_t i=0;i<sizeof(label)/sizeof(label[0]);i++){
        int gw,gh,xoff,yoff,advance,bearing;
        unsigned char* glyph=stbtt_GetCodepointBitmap(&font,scale,scale,label[i],&gw,&gh,&xoff,&yoff);
        if(!glyph){free(pixels);return NULL;}
        for(int y=0;y<gh;y++)for(int x=0;x<gw;x++){
            int dx=(int)roundf(pen)+xoff-left+2+x,dy=yoff-top+2+y;
            if(dx<0||dy<0||dx>=w||dy>=h){stbtt_FreeBitmap(glyph,NULL);free(pixels);return NULL;}
            unsigned a=glyph[y*gw+x];uint32_t* target=&pixels[(size_t)dy*w+dx];
            a+=(*target>>24)*(255-a)/255;
            *target=(a<<24)|UINT32_C(0xffffff);
        }
        stbtt_FreeBitmap(glyph,NULL);
        stbtt_GetCodepointHMetrics(&font,label[i],&advance,&bearing);pen+=advance*scale;
    }
    *width=w;*height=h;return pixels;
}
#endif

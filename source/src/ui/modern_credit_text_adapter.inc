/* Private MRV-996 adapter proposal; not integrated. No title-page data here.
 * Place after modern_button_text.inc, use only a verified exact page mapping.
 * Original logo/artwork/unmapped pages intentionally return false.
 */
#include "modern_credit_text_layout.h"
static bool credit_native_measure(int font,const char* text,CreditGlyphBounds* b,void* context)
{
    (void)context;
    if(font<0 || font>=FONT_COUNT || !fonts[font].texture || !text || !*text) return false;
    NativeFont* face=&fonts[font];
    if(!isfinite(face->density)||face->density<=0||!isfinite(face->size)||face->size<=0) return false;
    for(const char* p=text;*p;) {
        const char* start=p;
        int c=codepoint(&p);
        size_t bytes=c<0x80?1:c<0x800?2:c<0x10000?3:4;
        /* Preserve the native renderer's explicit UTF-8 punctuation normalization;
         * only these exact sequences may have an ASCII-sized decoded glyph. */
        if((size_t)(p-start)==3 && (unsigned char)start[0]==0xe2 && (unsigned char)start[1]==0x80
            && (unsigned char)start[2]>=0x93 && (unsigned char)start[2]<=0x94 && c=='-') bytes=3;
        int index=glyph_index(c);
        if(c<32 || (c>=127 && c<=159) || index<0 || index>=TEXT_GLYPHS
            || (size_t)(p-start)!=bytes || (c=='?' && *start!='?')
            || !face->credit_glyph_coverage[index]) return false;
        const stbtt_packedchar* g=&face->glyphs[index];
        if(!isfinite(g->xadvance)||g->xadvance<0) return false;
        if(credit_spacing_codepoint(c)) {
            if(g->xadvance<=0) return false; /* A real blank space still advances. */
        } else if(!(g->x1>g->x0 && g->y1>g->y0
                && isfinite(g->xoff) && isfinite(g->yoff)
                && isfinite(g->xoff2) && isfinite(g->yoff2)
                && g->xoff2>g->xoff && g->yoff2>g->yoff)) {
            return false; /* Never silently omit a printable name glyph. */
        }
    }
    SDL_FRect r=button_text_bounds(font,text);
    *b=(CreditGlyphBounds){r.x,r.y,r.x+r.w,r.y+r.h,text_measure(font,text)};
    return true;
}
static bool credit_prepare_native_text(const CreditTextPage* p,SDL_FRect panel,CreditLayout* l)
{
    *l=(CreditLayout){0};
    if(!p || !p->rows || !p->count || p->count>CREDIT_MAX_ROWS) return false;
    /* Preserve the original table's semantic font markers and factual order;
     * role and section rows use real Noto Serif SemiBold from Heading.ttf. */
    CreditTextRow rows[CREDIT_MAX_ROWS];
    for(size_t i=0;i<p->count;i++){
        rows[i]=p->rows[i];
        if(rows[i].font==2) rows[i].font=CREDIT_ROLE_FONT;
        else if(rows[i].font==3) rows[i].font=CREDIT_SECTION_FONT;
    }
    CreditTextPage styled=*p;
    styled.rows=rows;
    return credit_text_layout(&styled,(CreditRect){panel.x,panel.y,panel.w,panel.h},
            28,4,.8,credit_native_measure,NULL,l);
}
static void credit_render_native_text(const CreditLayout* l,Uint8 light)
{
    /* All rows fit and are measured before any draw: a failed page never leaves partial text.
       Existing caller has already rendered hud_panel; do not touch album state or audio. */
    SDL_Color color=MENU_IVORY;
    color.r=(Uint8)((unsigned)color.r*light/255);
    color.g=(Uint8)((unsigned)color.g*light/255);
    color.b=(Uint8)((unsigned)color.b*light/255);
    for(size_t i=0;i<l->count;i++){
        const CreditPlacedRow* r=&l->rows[i];
        text_draw_scaled(r->font,r->text,r->x,r->y,color,l->scale);
    }
}

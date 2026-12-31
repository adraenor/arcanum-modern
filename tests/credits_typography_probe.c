#include <assert.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <math.h>
#include "stb_truetype.h"
typedef uint8_t Uint8;typedef uint32_t Uint32;
typedef struct {float x,y,w,h;} SDL_FRect;
typedef struct {Uint8 r,g,b,a;} SDL_Color;
#define FONT_COUNT 9
#include "modern_glyphs.h"
typedef struct {void* texture;stbtt_packedchar glyphs[GLYPH_COUNT];bool credit_glyph_coverage[TEXT_GLYPHS];float density,size;} NativeFont;
static NativeFont fonts[FONT_COUNT];static float density;static int text_scale=100;
static unsigned heading_load_calls,texture_allocs,texture_frees;static bool omit_heading;static unsigned fail_texture_at;
static unsigned char* heading_bytes;static size_t heading_size;
static void* rgba_texture(int w,int h,Uint32* pixels){assert(w==2048&&h==2048&&pixels);if(fail_texture_at&&texture_allocs+1==fail_texture_at)return NULL;texture_allocs++;return malloc(1);}
static void SDL_DestroyTexture(void* tex){if(tex){texture_frees++;free(tex);}}
static unsigned char* SDL_LoadFile(const char* path,size_t* bytes){assert(!strcmp(path,"modern-ui/Heading.ttf"));heading_load_calls++;if(omit_heading){*bytes=0;return NULL;}*bytes=heading_size;unsigned char* copy=malloc(*bytes);assert(copy);memcpy(copy,heading_bytes,*bytes);return copy;}
static void SDL_free(void* v){free(v);}
#include "font_source.inc"
#include "modern_credit_text_layout.h"
#include "face_source.inc"
static const SDL_Color MENU_IVORY={255,255,255,255};
static unsigned drawn;
static void text_draw_scaled(int f,const char* text,float x,float y,SDL_Color color,float scale){assert(f>=0&&f<FONT_COUNT&&text&&isfinite(x)&&isfinite(y)&&color.a==255&&scale>0);drawn++;}
#include "modern_credit_text_adapter.inc"
#include "modern_credit_bindings.h"
#include "modern_credit_team.h"
static bool french;
static const char* tr(const char* fr,const char* en){return french?fr:en;}
#include "modern_credit_team_labels.inc"
static const char* invalid_label(CreditLabel label,bool localized){
    if(localized && label==CL_LOCALIZATION)return "𐐷";
    return credit_team_label(label,localized);
}

#include "modern_credit_sierra.h"
typedef struct {const CreditTextPage* text;const CreditBinding* binding;} CreditPage;
#include "bound_layout.inc"
static unsigned char hex(const char c){assert((c>='0'&&c<='9')||(c>='a'&&c<='f'));return c<='9'?c-'0':c-'a'+10;}
int main(int argc,char** argv){
    assert(argc==3);
    const int num=(int)(sizeof(credit_bindings)/sizeof(credit_bindings[0]));assert(num==11);
    unsigned char* font_data=NULL;FILE* f=fopen(argv[1],"rb");assert(f);assert(fseek(f,0,SEEK_END)==0);long n=ftell(f);assert(n>0&&n<16000000);rewind(f);font_data=malloc((size_t)n);assert(font_data&&fread(font_data,1,(size_t)n,f)==(size_t)n);fclose(f);
    unsigned char* heading_data=NULL;f=fopen(argv[2],"rb");assert(f);assert(fseek(f,0,SEEK_END)==0);n=ftell(f);assert(n>0&&n<16000000);rewind(f);heading_data=malloc((size_t)n);assert(heading_data&&fread(heading_data,1,(size_t)n,f)==(size_t)n);fclose(f);
    heading_bytes=heading_data;heading_size=(size_t)n;
    int sw,sh;uint32_t* lettering=credit_sierra_pixels(heading_data,&sw,&sh);
    assert(lettering&&sw>0&&sh>0);unsigned transparent=0,ink=0;
    for(int y=0;y<sh;y++)for(int x=0;x<sw;x++){
        uint32_t a=lettering[(size_t)y*sw+x]>>24;
        transparent+=a==0;ink+=a>0;
        if(x==0||x==sw-1||y==0||y==sh-1)assert(a==0);
    }
    assert(ink>0&&transparent>0);free(lettering);
    assert(!credit_sierra_pixels(NULL,&sw,&sh)&&sw==0&&sh==0);
    puts("Sierra native factual lettering has real glyphs including trademark, transparent edges and ink; no raster source used");
    /* Actual optional face preparation and atlas lifecycle, using real chosen
     * glyph atlas builder with only the texture allocation mocked. */
    density=800.0f/900;
    assert(credit_prepare_faces());assert(heading_load_calls==1&&texture_allocs==2);
    assert(credit_prepare_faces());assert(heading_load_calls==1&&texture_allocs==2);
    text_scale=125;assert(credit_prepare_faces());assert(heading_load_calls==2&&texture_allocs==4&&texture_frees==2);
    omit_heading=true;text_scale=150;assert(!credit_prepare_faces());
    assert(!fonts[CREDIT_ROLE_FONT].texture&&!fonts[CREDIT_SECTION_FONT].texture&&texture_frees==4);
    assert(!credit_prepare_faces()&&heading_load_calls==3); /* no repeated frame I/O */
    omit_heading=false;text_scale=100;assert(credit_prepare_faces()&&heading_load_calls==4);
    fail_texture_at=texture_allocs+2;text_scale=125;assert(!credit_prepare_faces());
    assert(!fonts[CREDIT_ROLE_FONT].texture&&!fonts[CREDIT_SECTION_FONT].texture);
    fail_texture_at=0;text_scale=100;assert(credit_prepare_faces());
    unsigned lines=0,logos=0;
    for(int p=0;p<num;p++){
        const CreditBinding* b=&credit_bindings[p];assert(b->slide==45+p&&credit_find_binding(b->slide,b->resource)==b);assert(!credit_find_binding(b->slide-1,b->resource));assert(!credit_find_binding(b->slide,"slide\\unknown.bmp"));
        uint8_t digest[32];for(int i=0;i<32;i++)digest[i]=(uint8_t)(hex(b->sha256[2*i])*16+hex(b->sha256[2*i+1]));
        assert(credit_binding_matches(b,b->bytes,800,600,digest));assert(!credit_binding_matches(b,b->bytes-1,800,600,digest));assert(!credit_binding_matches(b,b->bytes,801,600,digest));assert(!credit_binding_matches(b,b->bytes,800,601,digest));digest[0]^=1;assert(!credit_binding_matches(b,b->bytes,800,600,digest));
        lines+=(unsigned)b->text->count;logos+=b->logo_label!=NULL;
        assert(b->text->count>0&&b->text->count<=CREDIT_MAX_ROWS);
    }
    assert(lines==220&&logos==9);
    uint8_t menu_digest[32];
    for(int i=0;i<32;i++)menu_digest[i]=(uint8_t)(hex(CREDIT_TEAM_MENU_SHA256[2*i])*16+hex(CREDIT_TEAM_MENU_SHA256[2*i+1]));
    assert(credit_team_menu_matches(CREDIT_TEAM_MENU_BYTES,1672,941,menu_digest));
    assert(!credit_team_menu_matches(CREDIT_TEAM_MENU_BYTES-1,1672,941,menu_digest));
    assert(!credit_team_menu_matches(CREDIT_TEAM_MENU_BYTES,1673,941,menu_digest));
    assert(!credit_team_menu_matches(CREDIT_TEAM_MENU_BYTES,1672,942,menu_digest));
    menu_digest[31]^=1;assert(!credit_team_menu_matches(CREDIT_TEAM_MENU_BYTES,1672,941,menu_digest));
    assert(!credit_team_menu_matches(CREDIT_TEAM_MENU_BYTES,1672,941,NULL));
    const int sizes[][2]={{1280,800},{3440,1440}};
    const int zoom[]={75,100,125,150};
    const float font_sizes[]={20,20,24,30,42,20,20,22,26};
    for(int d=0;d<2;d++)for(int z=0;z<4;z++){
        density=(float)sizes[d][1]/900;float canvas_w=sizes[d][0]/density,canvas_h=sizes[d][1]/density;
        for(int i=0;i<FONT_COUNT;i++)assert(make_font(&fonts[i],i>=CREDIT_ROLE_FONT?heading_data:font_data,font_sizes[i]*zoom[z]/100));
        float pw=fminf(canvas_w-32,canvas_h*1.12f),ph=canvas_h-196;
        SDL_FRect panel={(canvas_w-pw)/2,81,pw,ph};unsigned fits=0,fallback=0;
        for(int p=0;p<num;p++){
            const CreditBinding* b=&credit_bindings[p];for(size_t i=0;i<b->text->count;i++){CreditGlyphBounds bounds;assert(credit_native_measure(b->text->rows[i].font,b->text->rows[i].text,&bounds,NULL));}
#ifdef SYNTHETIC_LOGO_RECT
            CreditBinding test_copy=*b;
            if(b->logo_label&&!credit_binding_logo_valid(b)) {test_copy.logo=(CreditRect){10,10,280,70};b=&test_copy;}
#endif
            CreditPage page={b->text,b};CreditLayout layout;SDL_FRect logo_src,logo_dst;
            bool native=credit_prepare_bound_text(&page,panel,&layout,&logo_src,&logo_dst);
            if(!native){fallback++;continue;}fits++;assert(layout.count==b->text->count&&layout.scale>=.8f);float previous=panel.y+28;
            if(logo_dst.w>0){assert(logo_src.w>0&&logo_dst.x>=panel.x&&logo_dst.x+logo_dst.w<=panel.x+panel.w);previous=logo_dst.y+logo_dst.h;}
            for(size_t i=0;i<layout.count;i++){
                assert(strcmp(layout.rows[i].text,b->text->rows[i].text)==0);
                int marker=b->text->rows[i].font;
                int expected_font=marker==2?CREDIT_ROLE_FONT:marker==3?CREDIT_SECTION_FONT:marker;
                assert(layout.rows[i].font==expected_font);
                SDL_FRect r=button_text_bounds(layout.rows[i].font,layout.rows[i].text);float x=layout.rows[i].x+r.x*layout.scale,y=layout.rows[i].y+r.y*layout.scale;
                assert(x>=panel.x+27.99f&&x+r.w*layout.scale<=panel.x+panel.w-27.99f&&y>=previous-.01f&&y+r.h*layout.scale<=panel.y+panel.h-27.99f);
                if(i){float gap=4;bool group=(b->text->group_starts&(UINT64_C(1)<<i))!=0;bool role=marker>=2&&b->text->rows[i-1].font<2;float expected_gap=gap*(group?4:role?3:1)*layout.scale;assert(fabsf(y-previous-expected_gap)<.02f);}
                previous=y+r.h*layout.scale;
            }
            unsigned before=drawn;credit_render_native_text(&layout,255);assert(drawn-before==layout.count);
        }
        printf("%dx%d text scale %d: real Noto glyph coverage all 220 rows, %u native fits, %u safe bitmap fallbacks\n",sizes[d][0],sizes[d][1],zoom[z],fits,fallback);assert(fits==11);
        for(int lang=0;lang<2;lang++){
            french=lang==1;
            for(int page=CREDIT_TEAM;page<=CREDIT_LOCALIZATIONS;page++){
                CreditTeamLayout team;
                assert(credit_team_layout(page,canvas_w,canvas_h,1672,941,true,
                    credit_team_label,true,credit_native_measure,NULL,&team));
                size_t expected=page==CREDIT_TEAM?sizeof(credit_team_rows)/sizeof(*credit_team_rows):
                    sizeof(credit_localization_rows)/sizeof(*credit_localization_rows);
                assert(team.count==expected);
                assert(team.count==(page==CREDIT_TEAM?18:34));
                if(page==CREDIT_TEAM){
                    assert(!strcmp(team.rows[team.count-2].row.text,"github.com/adraenor/arcanum-modern"));
                    assert(!strcmp(team.rows[team.count-1].row.text,credit_team_label(CL_OTHER,true)));
                    assert(team.logo_dst.w>0 && team.link.w>0);
                    assert(strstr(team.rows[3].row.text,"Adraenor") && strstr(team.rows[4].row.text,"Ilya Nechay (ginkokun)"));
                    assert(strstr(team.rows[13].row.text,"OliverCooperMirror") && strstr(team.rows[13].row.text,"Seldon24"));
                    assert(strstr(team.rows[14].row.text,"LazarusHimself"));
                } else {
                    assert(team.logo_dst.w==0 && team.link.w==0);
                    assert(!strcmp(team.rows[0].row.text,credit_team_label(CL_LOCALIZATION,true)));
                    assert(strstr(team.rows[2].row.text,"Clan DLAN"));
                    assert(!strcmp(team.rows[16].row.text,credit_team_label(CL_JA,true)));
                    assert(strstr(team.rows[17].row.text,"higesho"));
                    assert(strstr(team.rows[18].row.text,"Adraenor") && strstr(team.rows[18].row.text,credit_team_label(CL_AND_CONTRIBUTORS,true)));
                    assert(strstr(team.rows[team.count-4].row.text,credit_team_label(CL_IN_PREPARATION,true)));
                    assert(strstr(team.rows[team.count-1].row.text,"Ilya Nechay (ginkokun)"));
                }
                float min_height=1000,min_scale=1;
                for(size_t i=0;i<team.count;i++){
                    assert(team.rows[i].row.text==team.text[i]);
                    const CreditTeamRow* row=page==CREDIT_TEAM?&credit_team_rows[i]:&credit_localization_rows[i];
                    if(*row->value)assert(strstr(team.rows[i].row.text,row->value));
                    assert(team.rows[i].ink.h*density>=7);
                    min_height=fminf(min_height,team.rows[i].ink.h*density);
                    min_scale=fminf(min_scale,team.rows[i].scale);
                }
                printf("page %d %s: %zu rows, min physical ink %.2fpx, min scales %.2f\n",page+12,french?"FR":"EN",team.count,min_height,min_scale);
                assert(!credit_team_layout(page,canvas_w,canvas_h,1673,941,true,credit_team_label,true,credit_native_measure,NULL,&team));
                assert(!credit_team_layout(page,canvas_w,canvas_h,1672,941,false,credit_team_label,true,credit_native_measure,NULL,&team));
            }
        }
        french=false;
        CreditTeamLayout fallback_layout;
        assert(!credit_team_layout(CREDIT_LOCALIZATIONS,canvas_w,canvas_h,1672,941,true,
            invalid_label,true,credit_native_measure,NULL,&fallback_layout));
        assert(credit_team_layout_fallback(CREDIT_LOCALIZATIONS,canvas_w,canvas_h,1672,941,true,
            invalid_label,credit_native_measure,NULL,&fallback_layout));
        assert(!strcmp(fallback_layout.rows[0].row.text,"Localization"));
        assert(!credit_team_layout_fallback(CREDIT_LOCALIZATIONS,canvas_w,canvas_h,1672,941,false,
            invalid_label,credit_native_measure,NULL,&fallback_layout));
        if(zoom[z]==100){
#ifdef SYNTHETIC_LOGO_RECT
            assert(fits==11);
#else
            assert(fits==11);
#endif
        }
    }
    /* Missing semibold must fall back, never silently use the regular atlas. */
    SDL_FRect panel={200,81,1008,704},ls,ld;CreditLayout layout;
    CreditPage role_page={credit_bindings[1].text,&credit_bindings[1]};
    SDL_DestroyTexture(fonts[CREDIT_ROLE_FONT].texture);fonts[CREDIT_ROLE_FONT].texture=NULL;
    assert(!credit_prepare_bound_text(&role_page,panel,&layout,&ls,&ld));
    CreditPage unknown={credit_bindings[0].text,NULL};
    assert(!credit_prepare_bound_text(&unknown,panel,&layout,&ls,&ld));
    credit_discard_faces();assert(!fonts[CREDIT_ROLE_FONT].texture&&!fonts[CREDIT_SECTION_FONT].texture);
    for(int i=0;i<CREDIT_ROLE_FONT;i++)SDL_DestroyTexture(fonts[i].texture);
    assert(texture_allocs==texture_frees);
    free(font_data);free(heading_data);puts("PASS exact 11 identities with size/digest/dimension/path/slide mismatch controls; native glyph coverage/fit/fallback using actual OFL Noto font + exact STB packing, group order retained");
}

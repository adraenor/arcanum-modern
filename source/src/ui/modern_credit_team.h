/* Renaissance credits, the approved private composition and factual roster.
 * No new graphical asset: the logo refers to the existing main-menu texture.
 * This page is independent of the original script-owned slide identities. */
#ifndef MODERN_CREDIT_TEAM_H
#define MODERN_CREDIT_TEAM_H
#include "modern_credit_text_layout.h"
#define CREDIT_TEAM_URL "https://github.com/adraenor/arcanum-modern"
#define CREDIT_TEAM_MENU_WIDTH 1672
#define CREDIT_TEAM_MENU_HEIGHT 941
#define CREDIT_TEAM_MENU_BYTES 2145636
#define CREDIT_TEAM_MENU_SHA256 "521492d3b68146b98449ae5593537230df50476efc8db510112ffad0fe191ecf"
#define CREDIT_TEAM_ROWS 33
/* Coordinates are relative to the approved 1066 x 711 panel mockup. Columns
 * are fixed, but glyph sizes adapt to real atlas ink/available cell dimensions. */
typedef struct { const char* text; int font; float x,y,w,h; bool gold; } CreditTeamRow;
static const CreditTeamRow credit_team_rows[]={
    {"An unofficial community project",1,533,159,990,28,false},
    {"Faithful Arcanum for modern systems, with optional enhancements",1,533,189,990,26,false},
    {"Project",CREDIT_SECTION_FONT,533,220,990,26,true},
    {"Adraenor — Project maintainer   ·   Ilya Nechay (ginkokun) — Contributor",1,533,248,990,26,false},
    {"Community foundations",CREDIT_SECTION_FONT,273,285,500,28,true},
    {"Arcanum Community Edition — Alex Batalov and contributors",1,273,315,500,21,false},
    {"Unofficial Arcanum Patch — Drog Black Tooth",1,273,338,500,21,false},
    {"UAP Hotfixes — Dergash",1,273,361,500,21,false},
    {"Arcanum Improved Descriptions — SCARaw and contributors",1,273,384,500,21,false},
    {"Project contributors & testing",CREDIT_SECTION_FONT,793,285,500,28,true},
    {"javicacheiro · xojltoh · hwang207",1,793,318,500,27,false},
    {"7guest · Arrjik · petrepatrasc",1,793,347,500,27,false},
    {"Localization",CREDIT_SECTION_FONT,533,410,990,30,true},
    {"Spanish — original: Clan DLAN",CREDIT_ROLE_FONT,273,443,500,19,false},
    {"UAP 091225: L@Zar0 · Renaissance adaptation: Adraenor",1,273,464,500,21,false},
    {"French — official localization team",CREDIT_ROLE_FONT,273,489,500,19,false},
    {"Philippe Tessier (participant) · Renaissance adaptation: Adraenor",1,273,510,500,21,false},
    {"German — official localization and voice teams",CREDIT_ROLE_FONT,273,535,500,19,false},
    {"Donor pack: Drog Black Tooth · Renaissance adaptation: Adraenor",1,273,556,500,21,false},
    {"Italian — original: Tommaso (Sololuminoso)",CREDIT_ROLE_FONT,273,581,500,19,false},
    {"Renaissance adaptation: Michele (MicheleLopsDev)",1,273,602,500,21,false},
    {"Russian — Grand Fix: Double G / Gentle_Giant, eml78",CREDIT_ROLE_FONT,793,443,500,19,false},
    {"Mini Fix: Thorn",1,793,464,500,19,false},
    {"Renaissance adaptation: Ilya Nechay (ginkokun)",1,793,485,500,19,false},
    {"Ukrainian — original: Artem Sylchuk (lu4nik)",CREDIT_ROLE_FONT,793,507,500,18,false},
    {"Renaissance adaptation: Ilya Nechay (ginkokun)",1,793,527,500,19,false},
    {"Polish — official: Play-It · UAP adaptation: Eselter",CREDIT_ROLE_FONT,793,549,500,18,false},
    {"Renaissance adaptation: Ilya Nechay (ginkokun)",1,793,569,500,19,false},
    {"Czech — original: Birdman and team · UAP adaptation: DDTerr",CREDIT_ROLE_FONT,793,591,500,18,false},
    {"Renaissance adaptation: Ilya Nechay (ginkokun)",1,793,611,500,19,false},
    {"Original Arcanum — Troika Games · Sierra",1,533,638,990,18,false},
    {"github.com/adraenor/arcanum-modern",1,533,658,990,18,true},
    {"And other project contributors",CREDIT_ROLE_FONT,533,678,990,23,false},
};
typedef struct {CreditPlacedRow row; float scale; CreditRect ink; bool gold;} CreditTeamPlaced;
typedef struct {CreditRect panel, logo_src, logo_dst, link, dividers[2]; CreditTeamPlaced rows[CREDIT_TEAM_ROWS];} CreditTeamLayout;
static bool credit_team_menu_matches(size_t bytes,int w,int h,const uint8_t digest[32])
{
    static const char hex[]="0123456789abcdef";
    if(!digest||bytes!=CREDIT_TEAM_MENU_BYTES||w!=CREDIT_TEAM_MENU_WIDTH||h!=CREDIT_TEAM_MENU_HEIGHT)return false;
    for(size_t i=0;i<32;i++)if(CREDIT_TEAM_MENU_SHA256[2*i]!=hex[digest[i]>>4]
        ||CREDIT_TEAM_MENU_SHA256[2*i+1]!=hex[digest[i]&15])return false;
    return true;
}
static bool credit_team_layout(float canvas_w,float canvas_h,float menu_w,float menu_h,bool admitted,
    CreditMeasure measure,void* context,CreditTeamLayout* out)
{
    if(!out) return false;
    *out=(CreditTeamLayout){0};
    if(!admitted || !measure || menu_w!=CREDIT_TEAM_MENU_WIDTH || menu_h!=CREDIT_TEAM_MENU_HEIGHT
        || !isfinite(canvas_w)||!isfinite(canvas_h) || canvas_w<900 || canvas_h<600) return false;
    float pw=fminf(canvas_w-32,1200), ph=canvas_h-196;
    if(ph<=0) return false;
    CreditRect panel={(canvas_w-pw)/2,81,pw,ph};
    float unit=fminf(pw/1066,ph/711), x=panel.x+(pw-1066*unit)/2,y=panel.y+(ph-711*unit)/2;
    /* Geometry verified in the existing composed native main-menu mockup. */
    CreditRect logo_src={624,147,427,174};
    CreditRect logo_dst={x+369*unit,y+20*unit,328*unit,328*174.0f/427*unit};
    if(logo_dst.y+logo_dst.h>y+159*unit || logo_src.x+logo_src.w>menu_w || logo_src.y+logo_src.h>menu_h) return false;
    for(size_t i=0;i<CREDIT_TEAM_ROWS;i++){
        const CreditTeamRow* row=&credit_team_rows[i];CreditGlyphBounds b;
        if(!measure(row->font,row->text,&b,context))return false;
        float w=b.right-b.left,h=b.bottom-b.top;
        if(!isfinite(w)||!isfinite(h)||w<=0||h<=0)return false;
        float scale=fminf(1,fminf(row->w*unit/w,row->h*unit/h));
        if(!isfinite(scale)||scale<=0)return false;
        CreditRect ink={x+row->x*unit-w*scale/2, y+row->y*unit+(row->h*unit-h*scale)/2,w*scale,h*scale};
        if(ink.x<panel.x||ink.y<panel.y||ink.x+ink.w>panel.x+panel.w||ink.y+ink.h>panel.y+panel.h)return false;
        for(size_t j=0;j<i;j++){
            CreditRect a=out->rows[j].ink;
            if(ink.x<a.x+a.w && a.x<ink.x+ink.w && ink.y<a.y+a.h && a.y<ink.y+ink.h)return false;
        }
        out->rows[i]=(CreditTeamPlaced){{ink.x-b.left*scale,ink.y-b.top*scale,row->font,row->text},scale,ink,row->gold};
    }
    out->panel=panel;out->logo_src=logo_src;out->logo_dst=logo_dst;
    out->dividers[0]=(CreditRect){x+532*unit,y+290*unit,2*unit,111*unit};
    out->dividers[1]=(CreditRect){x+532*unit,y+441*unit,2*unit,184*unit};
    CreditRect link=out->rows[CREDIT_TEAM_ROWS-2].ink;
    out->link=link;
    return true;
}
#endif

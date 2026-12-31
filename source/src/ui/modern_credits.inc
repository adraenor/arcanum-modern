/* The module script owns the order and the installed slide resources. */
#include "modern_credit_text_adapter.inc"
#include "modern_credit_bindings.h"
#include "modern_credit_team.h"
#include "modern_credit_team_labels.inc"
#include "modern_credit_sierra.h"
#include "../../../shared/world_updates_codec.h"

/* Load the already-admitted native menu texture from exactly the verified
 * bytes. Unknown/modded files keep the original SDL_LoadPNG path and merely
 * omit the optional extra pages; no extra asset or exported image is created. */
static bool credit_team_menu_admitted;
static SDL_Surface* credit_load_main_menu(const char* path)
{
    credit_team_menu_admitted=false;
    SDL_IOStream* file=SDL_IOFromFile(path,"rb");
    Sint64 size=file?SDL_GetIOSize(file):-1;
    void* data=NULL; SDL_Surface* surface=NULL;
    if(size==CREDIT_TEAM_MENU_BYTES){
        data=SDL_malloc((size_t)size);
        if(data && SDL_ReadIO(file,data,(size_t)size)==(size_t)size){
            uint8_t digest[32];rw_sha256(data,(size_t)size,digest);
            if(credit_team_menu_matches((size_t)size,CREDIT_TEAM_MENU_WIDTH,CREDIT_TEAM_MENU_HEIGHT,digest)){
                SDL_IOStream* memory=SDL_IOFromConstMem(data,(size_t)size);
                if(memory)surface=SDL_LoadPNG_IO(memory,true);
                if(surface && !credit_team_menu_matches((size_t)size,surface->w,surface->h,digest)){
                    SDL_DestroySurface(surface);surface=NULL;
                }
            }
        }
    }
    bool closed=!file||SDL_CloseIO(file);
    SDL_free(data);
    if(surface&&closed){credit_team_menu_admitted=true;return surface;}
    if(surface)SDL_DestroySurface(surface);
    return SDL_LoadPNG(path);
}

/* Only Credits need the two semibold atlases; keep other UI startup cost,
 * font sizes, text rendering and geometry unchanged. */
static float credit_face_density;
static int credit_face_scale;
static void credit_discard_faces(void)
{
    SDL_DestroyTexture(fonts[CREDIT_ROLE_FONT].texture);
    SDL_DestroyTexture(fonts[CREDIT_SECTION_FONT].texture);
    fonts[CREDIT_ROLE_FONT]=(NativeFont){0};
    fonts[CREDIT_SECTION_FONT]=(NativeFont){0};
}
static bool credit_prepare_faces(void)
{
    if(credit_face_density==density && credit_face_scale==text_scale)
        return fonts[CREDIT_ROLE_FONT].texture && fonts[CREDIT_SECTION_FONT].texture;
    credit_face_density=density;credit_face_scale=text_scale;
    size_t bytes=0;
    unsigned char* data=SDL_LoadFile("modern-ui/Heading.ttf",&bytes);
    bool ok=data && bytes>0
        && make_font(&fonts[CREDIT_ROLE_FONT],data,22*text_scale/100.0f)
        && make_font(&fonts[CREDIT_SECTION_FONT],data,26*text_scale/100.0f);
    SDL_free(data);
    if(!ok) credit_discard_faces();
    return ok;
}
static SDL_Texture* credit_sierra_texture;
static int credit_sierra_w,credit_sierra_h;
static bool credit_sierra_attempted;
static bool credit_prepare_sierra(void)
{
    if(credit_sierra_attempted)return credit_sierra_texture!=NULL;
    credit_sierra_attempted=true;
    size_t size=0;unsigned char* data=SDL_LoadFile("modern-ui/Heading.ttf",&size);
    if(!data||!size){SDL_free(data);return false;}
    uint32_t* pixels=credit_sierra_pixels(data,&credit_sierra_w,&credit_sierra_h);
    SDL_free(data);
    if(pixels){credit_sierra_texture=rgba_texture(credit_sierra_w,credit_sierra_h,pixels);free(pixels);}
    return credit_sierra_texture!=NULL;
}
static void credit_discard_sierra(void)
{
    SDL_DestroyTexture(credit_sierra_texture);credit_sierra_texture=NULL;
    credit_sierra_w=credit_sierra_h=0;credit_sierra_attempted=false;
}

typedef struct CreditPage {
    SDL_Texture* image;
    SDL_Surface* pixels;
    SDL_FRect crop;
    SDL_FPoint size;
    char voice[TIG_MAX_PATH];
    /* NULL until a source-authorized exact slide/content identity is available. */
    const CreditTextPage* text;
    const CreditBinding* binding;
} CreditPage;

/* Hash only an exact candidate pathname and size from the existing resolver.
 * Decode the same verified bytes in memory; unknown/modded/French pages retain
 * the ordinary SDL_LoadBMP path. Never write or export a source image. */
static SDL_Surface* credit_load_binding(const char* path,const char* resource,int slide,
    const CreditBinding** binding)
{
    *binding=NULL;
    const CreditBinding* b=credit_find_binding(slide,resource);
    if(b) {
        SDL_IOStream* file=SDL_IOFromFile(path,"rb");
        Sint64 size=file?SDL_GetIOSize(file):-1;
        void* data=NULL;
        SDL_Surface* surface=NULL;
        if(size>0 && size==(Sint64)b->bytes) {
            data=SDL_malloc((size_t)size);
            if(data && SDL_ReadIO(file,data,(size_t)size)==(size_t)size) {
                uint8_t digest[32];rw_sha256(data,(size_t)size,digest);
                if(credit_binding_matches(b,(size_t)size,b->width,b->height,digest)) {
                    SDL_IOStream* memory=SDL_IOFromConstMem(data,(size_t)size);
                    if(memory) surface=SDL_LoadBMP_IO(memory,true);
                    if(surface && !credit_binding_matches(b,(size_t)size,surface->w,surface->h,digest)) {
                        SDL_DestroySurface(surface);surface=NULL;
                    }
                }
            }
        }
        bool closed=!file || SDL_CloseIO(file);
        SDL_free(data);
        if(surface && closed) {*binding=b;return surface;}
        if(surface) SDL_DestroySurface(surface);
    }
    return SDL_LoadBMP(path);
}

/* The original logo uses the very same loaded texture, never a new asset.
 * No text or logo is drawn if any verified row/crop cannot safely fit. */
static bool credit_prepare_bound_text(const CreditPage* p,SDL_FRect panel,CreditLayout* layout,
    SDL_FRect* logo_src,SDL_FRect* logo_dst)
{
    *logo_src=*logo_dst=(SDL_FRect){0};
    if(!p->binding || !p->text || !credit_binding_logo_valid(p->binding)) return false;
    if(p->binding->logo_label) {
        CreditRect r=p->binding->logo;
        float aspect=r.w/r.h;
        float h=fminf(72,(panel.w-72)*.75f/aspect);
        if(!isfinite(h)||h<24||panel.h<=h+96) return false;
        float w=h*aspect;
        *logo_src=(SDL_FRect){r.x,r.y,r.w,r.h};
        *logo_dst=(SDL_FRect){panel.x+(panel.w-w)/2,panel.y+18,w,h};
        panel.y+=h+10;panel.h-=h+10;
    }
    return credit_prepare_native_text(p->text,panel,layout);
}

/* Compare a coarse grid to group cards painted on the same background.
 * Cards with independent artwork keep their complete image. */
static bool credit_same_background(const SDL_Surface* a,const SDL_Surface* b)
{
    if(!a || !b || a->w!=b->w || a->h!=b->h) return false;
    int similar=0;
    for(int row=0;row<12;row++) {
        int y=(2*row+1)*a->h/24;
        for(int col=0;col<16;col++) {
            int x=(2*col+1)*a->w/32;
            const Uint8* p=(const Uint8*)a->pixels+y*a->pitch+4*x;
            const Uint8* q=(const Uint8*)b->pixels+y*b->pitch+4*x;
            if(abs(p[0]-q[0])<40 && abs(p[1]-q[1])<40 && abs(p[2]-q[2])<40) similar++;
        }
    }
    return similar>=170;
}

static SDL_FRect credit_text_crop(const SDL_Surface* page,const SDL_Surface* paper)
{
    SDL_FRect full={0,0,(float)page->w,(float)page->h};
    int left=page->w,right=-1,top=page->h,bottom=-1;
    int lines=0,band_height=0,max_band=0;
    for(int y=0;y<page->h;y++) {
        const Uint8* p=(const Uint8*)page->pixels+y*page->pitch;
        const Uint8* q=(const Uint8*)paper->pixels+y*paper->pitch;
        int last=-8,previous=-8;
        bool row=false;
        for(int x=0;x<page->w;x++,p+=4,q+=4) {
            /* The first test also finds headings repeated on multiple cards.
             * The second finds varying bright lettering of any hue. */
            bool ink=(p[0]>=220 && p[1]>=47 && p[1]<105 && abs(p[2]-p[1])<=4 && p[0]-p[1]>135)
                || p[0]-q[0]>80 || p[1]-q[1]>80 || p[2]-q[2]>80;
            if(!ink) continue;
            if(x-previous<=7) {
                left=SDL_min(left,previous);right=SDL_max(right,x);
                row=true;
            }
            previous=last;
            last=x;
        }
        if(row) {
            if(!band_height) lines++;
            band_height++;
            max_band=SDL_max(max_band,band_height);
            top=SDL_min(top,y);bottom=y;
        } else band_height=0;
    }
    /* A blank card, a lone emblem or a large illustration supplies too little
     * evidence for trimming. Keep the original aspect and every pixel. */
    if(lines<3 || max_band>page->h/7 || right-left<page->w/18 || bottom-top<page->h/10) return full;
    int margin=SDL_max(8,page->h/44);
    left=SDL_max(0,left-margin/2);right=SDL_min(page->w,right+1+margin/2);
    top=SDL_max(0,top-margin);bottom=SDL_min(page->h,bottom+1+margin);
    return (SDL_FRect){(float)left,(float)top,(float)(right-left),(float)(bottom-top)};
}

static void credit_prepare_crops(CreditPage* pages,int count)
{
    int reference=-1,best=1;
    for(int i=0;i<count;i++) {
        int matches=0;
        for(int j=0;j<count;j++) {
            if(credit_same_background(pages[i].pixels,pages[j].pixels)) matches++;
        }
        if(matches>best) {best=matches;reference=i;}
    }
    if(reference<0) return;
    SDL_Surface* exemplar=pages[reference].pixels;
    SDL_Surface* paper=SDL_DuplicateSurface(exemplar);
    if(!paper) return;
    /* The registered cards share a dark printed background. Its dimmest
     * channel values suppress both the stained glass and the blue globe. */
    for(int i=0;i<count;i++) {
        SDL_Surface* image=pages[i].pixels;
        if(!credit_same_background(exemplar,image)) continue;
        for(int y=0;y<image->h;y++) {
            Uint8* dst=(Uint8*)paper->pixels+y*paper->pitch;
            const Uint8* src=(const Uint8*)image->pixels+y*image->pitch;
            for(int x=0;x<image->w*4;x++) dst[x]=SDL_min(dst[x],src[x]);
        }
    }
    for(int i=0;i<count;i++) {
        if(credit_same_background(exemplar,pages[i].pixels))
            pages[i].crop=credit_text_crop(pages[i].pixels,paper);
    }
    SDL_DestroySurface(paper);
}

/* A trimmed page keeps the printed background around its text. Widen or heighten
 * the crop to the shape of the panel, so that the background reaches the frame
 * instead of ending in a visible strip. The picture has no more to show beyond
 * its own edges, and a page that already fills the panel stays as it is. */
static SDL_FRect credit_fill_panel(SDL_FRect crop,SDL_FPoint size,float aspect)
{
    float w=fminf(size.x,fmaxf(crop.w,crop.h*aspect));
    float h=fminf(size.y,fmaxf(crop.h,crop.w/aspect));
    crop.x=SDL_clamp(crop.x-(w-crop.w)/2,0,size.x-w);
    crop.y=SDL_clamp(crop.y-(h-crop.h)/2,0,size.y-h);
    crop.w=w;crop.h=h;
    return crop;
}

enum CreditAction { CREDIT_NONE, CREDIT_PREVIOUS, CREDIT_PAUSE, CREDIT_NEXT, CREDIT_RETURN, CREDIT_LINK };
static struct {
    CreditPage* pages;
    int index, count, original_count;
    bool paused, team_unavailable;
    SDL_FRect team_link;
    enum CreditAction pressed, action;
    Uint64 page_started;
} album;

static bool credit_is_team(void)
{
    return album.index==album.original_count && album.count>album.original_count;
}

static bool credit_is_extra(void)
{
    return album.index>=album.original_count && album.index<album.count;
}

static SDL_FRect credit_rect(CreditRect r)
{
    return (SDL_FRect){r.x,r.y,r.w,r.h};
}

static bool credit_prepare_extra(CreditExtraPage page,CreditTeamLayout* team)
{
    return main_menu_texture && credit_prepare_faces()
        && credit_team_layout_fallback(page,canvas_w,canvas_h,main_menu_width,main_menu_height,credit_team_menu_admitted,
            credit_team_label,credit_native_measure,NULL,team);
}

static void credit_render_team(const CreditTeamLayout* team,Uint8 light)
{
    SDL_FRect src=credit_rect(team->logo_src),dst=credit_rect(team->logo_dst);
    if(dst.w>0){
        SDL_SetTextureColorMod(main_menu_texture,light,light,light);
        SDL_RenderTexture(renderer,main_menu_texture,&src,&dst);
        SDL_SetTextureColorMod(main_menu_texture,255,255,255);
    }
    SDL_Color divider={(Uint8)(75u*light/255),(Uint8)(64u*light/255),(Uint8)(49u*light/255),255};
    fill(credit_rect(team->divider),divider);
    SDL_Color edge={(Uint8)(119u*light/255),(Uint8)(92u*light/255),(Uint8)(60u*light/255),255};
    if(dst.w>0)outline((SDL_FRect){dst.x-2,dst.y-2,dst.w+4,dst.h+4},edge);
    for(size_t i=0;i<team->count;i++){
        const CreditTeamPlaced* row=&team->rows[i];
        SDL_Color color=row->gold?GOLD:MENU_IVORY;
        color.r=(Uint8)((unsigned)color.r*light/255);
        color.g=(Uint8)((unsigned)color.g*light/255);
        color.b=(Uint8)((unsigned)color.b*light/255);
        text_draw_scaled(row->row.font,row->row.text,row->row.x,row->row.y,color,row->scale);
    }
}

static SDL_FRect credit_button(enum CreditAction action)
{
    float width=fminf(202,(canvas_w-40)/4);
    /* The enum may be unsigned: Previous and Pause need negative offsets. */
    const int offset=(int)action-(int)CREDIT_PREVIOUS-2;
    return (SDL_FRect){canvas_w/2+offset*width+3,
        canvas_h-69,width-6,52};
}

static bool credit_available(enum CreditAction action)
{
    return (action!=CREDIT_PREVIOUS || album.index>0)
        && (action!=CREDIT_NEXT || album.index+1<album.count);
}

static bool credit_event(SDL_Event* event)
{
    if(event->type==SDL_EVENT_KEY_DOWN || event->type==SDL_EVENT_KEY_UP) {
        if(event->type==SDL_EVENT_KEY_DOWN && !event->key.repeat) {
            switch(event->key.scancode) {
            case SDL_SCANCODE_KP_4:
            case SDL_SCANCODE_LEFT: album.action=CREDIT_PREVIOUS; break;
            case SDL_SCANCODE_KP_6:
            case SDL_SCANCODE_RIGHT: album.action=CREDIT_NEXT; break;
            case SDL_SCANCODE_SPACE: album.action=CREDIT_PAUSE; break;
            case SDL_SCANCODE_ESCAPE: album.action=CREDIT_RETURN; break;
            default: break;
            }
        }
        return true;
    }
    if(event->type==SDL_EVENT_WINDOW_FOCUS_LOST) album.pressed=CREDIT_NONE;
    if(event->type==SDL_EVENT_MOUSE_BUTTON_DOWN || event->type==SDL_EVENT_MOUSE_BUTTON_UP) {
        int w,h;
        SDL_GetWindowSize(window,&w,&h);
        enum CreditAction hit=CREDIT_NONE;
        if(w>0 && h>0 && event->button.button==SDL_BUTTON_LEFT) {
            for(int i=CREDIT_PREVIOUS;i<=CREDIT_RETURN;i++)
                if(credit_available(i) && inside(credit_button(i),event->button.x*canvas_w/w,event->button.y*canvas_h/h)) hit=i;
            if(hit==CREDIT_NONE && credit_is_team() && album.team_link.w>0
                && inside(album.team_link,event->button.x*canvas_w/w,event->button.y*canvas_h/h)) hit=CREDIT_LINK;
        }
        if(event->button.down) album.pressed=hit;
        else {
            if(hit!=CREDIT_NONE && hit==album.pressed) album.action=hit;
            album.pressed=CREDIT_NONE;
        }
        return true;
    }
    return event->type==SDL_EVENT_MOUSE_MOTION || event->type==SDL_EVENT_MOUSE_WHEEL;
}

static void draw_credits(SDL_Renderer* target)
{
    renderer=target;
    update_geometry();
    int old_w,old_h,w,h;
    SDL_RendererLogicalPresentation old_mode;
    SDL_GetRenderLogicalPresentation(renderer,&old_w,&old_h,&old_mode);
    SDL_SetRenderLogicalPresentation(renderer,(int)canvas_w,(int)canvas_h,SDL_LOGICAL_PRESENTATION_LETTERBOX);
    fill((SDL_FRect){0,0,canvas_w,canvas_h},(SDL_Color){0,0,0,255});
    float decor_scale=fmaxf(canvas_w/1672,canvas_h/941);
    SDL_FRect decor={(canvas_w-1672*decor_scale)/2,(canvas_h-941*decor_scale)/2,
        1672*decor_scale,941*decor_scale};
    SDL_SetTextureColorMod(single_player_texture,135,135,135);
    SDL_RenderTexture(renderer,single_player_texture,NULL,&decor);
    SDL_SetTextureColorMod(single_player_texture,255,255,255);
    SDL_FRect title={canvas_w/2-145,12,290,61};
    menu_plaque(title,true,false);
    centered(3,menu_text(sub_5496C0(MM_WINDOW_MAINMENU)->num+2),canvas_w/2,title.y+8,GOLD);

    CreditTeamLayout team_layout;
    bool extra=credit_is_extra();
    album.team_link=(SDL_FRect){0};
    bool native_team=extra && credit_prepare_extra(credit_is_team()?CREDIT_TEAM:CREDIT_LOCALIZATIONS,&team_layout);
    if(extra && !native_team) album.team_unavailable=true;
    /* If a resize invalidates the optional page, render the last valid original
     * until the navigation loop safely returns to it. Never dereference a virtual page. */
    CreditPage* current=&album.pages[extra?album.original_count-1:album.index];
    float panel_h=canvas_h-196;
    float panel_w=fminf(canvas_w-32,fmaxf(canvas_h*.69f,
        fminf(canvas_h*1.12f,panel_h*current->crop.w/current->crop.h+30)));
    SDL_FRect panel={(canvas_w-panel_w)/2,81,panel_w,panel_h};
    /* Text panel is selected only when every verified row fits. Otherwise the
     * pre-existing image path (including its original panel geometry) is unchanged. */
    float text_w=fminf(canvas_w-32,canvas_h*1.12f);
    SDL_FRect text_panel={(canvas_w-text_w)/2,81,text_w,panel_h};
    CreditLayout text_layout;
    SDL_FRect logo_src,logo_dst;
    bool native_text=current->binding && credit_prepare_faces()
        && credit_prepare_bound_text(current,text_panel,&text_layout,&logo_src,&logo_dst);
    if(native_team) panel=credit_rect(team_layout.panel);
    else if(native_text) panel=text_panel;
    SDL_BlendMode old_blend;
    SDL_GetRenderDrawBlendMode(renderer,&old_blend);
    SDL_SetRenderDrawBlendMode(renderer,SDL_BLENDMODE_BLEND);
    hud_panel(panel);
    SDL_SetRenderDrawBlendMode(renderer,old_blend);
    Uint64 age=SDL_GetTicks()-album.page_started;
    Uint8 light=age>=320?255:(Uint8)(255*age/320);
    if(native_team) {
        credit_render_team(&team_layout,light);
        album.team_link=credit_rect(team_layout.link);
    } else if(native_text) {
        if(logo_dst.w>0) {
            if(current->binding->logo_label && !strcmp(current->binding->logo_label,"SIERRA™")
                && credit_prepare_sierra()) {
                float scale=fminf(logo_dst.w/credit_sierra_w,logo_dst.h/credit_sierra_h);
                SDL_FRect label={logo_dst.x+(logo_dst.w-credit_sierra_w*scale)/2,
                    logo_dst.y+(logo_dst.h-credit_sierra_h*scale)/2,credit_sierra_w*scale,credit_sierra_h*scale};
                SDL_SetTextureColorMod(credit_sierra_texture,(Uint8)(214u*light/255),
                    (Uint8)(64u*light/255),(Uint8)(61u*light/255));
                SDL_RenderTexture(renderer,credit_sierra_texture,NULL,&label);
            } else {
                SDL_SetTextureColorMod(current->image,light,light,light);
                SDL_RenderTexture(renderer,current->image,&logo_src,&logo_dst);
            }
        }
        credit_render_native_text(&text_layout,light);
    } else {
        SDL_FRect crop=credit_fill_panel(current->crop,current->size,(panel.w-36)/(panel.h-36));
        float scale=fminf((panel.w-36)/crop.w,(panel.h-36)/crop.h);
        SDL_FRect page={canvas_w/2-crop.w*scale/2,
            panel.y+(panel.h-crop.h*scale)/2,crop.w*scale,crop.h*scale};
        SDL_SetTextureColorMod(current->image,light,light,light);
        SDL_RenderTexture(renderer,current->image,&crop,&page);
    }

    char number[32];
    snprintf(number,sizeof(number),"%d / %d",album.index+1,album.count);
    SDL_FRect counter={canvas_w/2-50,canvas_h-114,100,34};
    menu_plaque(counter,true,false);
    main_menu_label(counter,number,GOLD,false,false);
    SDL_GetWindowSize(window,&w,&h);
    float x,y;
    SDL_GetMouseState(&x,&y);
    if(w>0 && h>0) {mouse_x=x*canvas_w/w;mouse_y=y*canvas_h/h;}
    const char* labels[]={NULL,tr("Précédente","Previous"),
        album.paused?tr("Reprendre","Resume"):tr("Pause","Pause"),
        tr("Suivante","Next"),tr("Retour","Back")};
    for(int i=CREDIT_PREVIOUS;i<=CREDIT_RETURN;i++) {
        SDL_FRect rect=credit_button(i);
        bool available=credit_available(i), down=album.pressed==i;
        menu_plaque(rect,available,down);
        main_menu_label(rect,labels[i],menu_control_color(rect,false,available),down,false);
    }
    if(SDL_GetMouseFocus()==window) draw_art(0,(SDL_FRect){mouse_x,mouse_y,28,35},true);
    SDL_SetRenderLogicalPresentation(renderer,old_w,old_h,old_mode);
}

bool modern_ui_credits(const int* slides,int count,
    bool (*assets)(int,char*,size_t,char*,size_t))
{
    if(!enabled || !single_player_texture || !main_menu_texture || count<=0) return false;
    credit_face_density=0;credit_face_scale=0;
    CreditPage* pages=calloc(count,sizeof(*pages));
    if(!pages) return false;
    int loaded=0;
    for(;loaded<count;loaded++) {
        char bmp[TIG_MAX_PATH],path[TIG_MAX_PATH];
        if(!assets(slides[loaded],bmp,sizeof(bmp),pages[loaded].voice,sizeof(pages[loaded].voice))
            || !tig_file_extract(bmp,path)) break;
        SDL_Surface* surface=credit_load_binding(path,bmp,slides[loaded],&pages[loaded].binding);
        if(!surface) break;
        if(pages[loaded].binding) pages[loaded].text=pages[loaded].binding->text;
        pages[loaded].image=SDL_CreateTextureFromSurface(renderer,surface);
        pages[loaded].size=(SDL_FPoint){(float)surface->w,(float)surface->h};
        pages[loaded].crop=(SDL_FRect){0,0,(float)surface->w,(float)surface->h};
        if(pages[loaded].image) pages[loaded].pixels=SDL_ConvertSurface(surface,SDL_PIXELFORMAT_RGBA32);
        SDL_DestroySurface(surface);
        if(!pages[loaded].image) break;
        SDL_SetTextureScaleMode(pages[loaded].image,SDL_SCALEMODE_LINEAR);
    }
    if(loaded==count) credit_prepare_crops(pages,count);
    for(int i=0;i<loaded;i++) SDL_DestroySurface(pages[i].pixels);
    if(loaded==count) {
        album.pages=pages;
        album.original_count=count;
        CreditTeamLayout team_layout;
        album.count=count+((credit_prepare_extra(CREDIT_TEAM,&team_layout)
            && credit_prepare_extra(CREDIT_LOCALIZATIONS,&team_layout))?2:0);
        tig_video_set_slide_overlay(draw_credits);
        gsound_stop_all(25);
        tig_sound_handle_t music=gsound_play_music_indefinitely("sound\\music\\DwarvenMusic.mp3",25);
        bool quit=false;
        while(album.index<album.count && !quit) {
            album.page_started=SDL_GetTicks();
            Uint64 elapsed=0,previous=album.page_started;
            tig_sound_handle_t voice=credit_is_extra()?TIG_SOUND_HANDLE_INVALID:gsound_play_voice(pages[album.index].voice,0);
            for(;;) {
                tig_ping();
                TigMessage msg;
                while(tig_message_dequeue(&msg)==TIG_OK) {
                    if(msg.type==TIG_MESSAGE_QUIT) {
                        tig_message_enqueue(&msg);
                        quit=true;
                        break;
                    }
                }
                Uint64 now=SDL_GetTicks();
                if(!album.paused) elapsed+=now-previous;
                previous=now;
                enum CreditAction action=album.action;
                album.action=CREDIT_NONE;
                if(quit || action==CREDIT_RETURN) {quit=true;break;}
                if(album.team_unavailable) {
                    /* Optional extra pages cannot displace an original on resize. */
                    album.team_unavailable=false;
                    album.count=album.original_count;
                    album.index=album.original_count-1;
                    album.team_link=(SDL_FRect){0};
                    break;
                }
                if(action==CREDIT_LINK && credit_is_team() && album.team_link.w>0) SDL_OpenURL(CREDIT_TEAM_URL);
                if(action==CREDIT_PAUSE) album.paused=!album.paused;
                if((action==CREDIT_NEXT || action==CREDIT_PREVIOUS) && credit_available(action)) {
                    album.paused=true;
                    album.index+=action==CREDIT_NEXT?1:-1;
                    break;
                }
                if(!album.paused && elapsed>=(credit_is_extra()?30000:10000)
                    && (voice==TIG_SOUND_HANDLE_INVALID || !tig_sound_is_playing(voice))) {
                    album.index++;
                    break;
                }
                tig_video_flip();
                SDL_Delay(10);
            }
            if(voice!=TIG_SOUND_HANDLE_INVALID) tig_sound_destroy(voice);
        }
        tig_video_set_slide_overlay(NULL);
        if(music!=TIG_SOUND_HANDLE_INVALID) tig_sound_destroy(music);
        memset(&album,0,sizeof(album));
        if(SDL_GetMouseFocus()==window) {
            SDL_FRect credits=main_menu_plaque(main_menu_bounds(),2);
            int w,h;
            SDL_GetWindowSize(window,&w,&h);
            SDL_WarpMouseInWindow(window,(credits.x+credits.w/2)*w/canvas_w,
                (credits.y+credits.h/2)*h/canvas_h);
        }
    }
    for(int i=0;i<loaded;i++) SDL_DestroyTexture(pages[i].image);
    credit_discard_faces();credit_face_density=0;credit_face_scale=0;
    credit_discard_sierra();
    free(pages);
    return loaded==count;
}

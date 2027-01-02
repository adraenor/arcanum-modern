"""Compile the autosave controller against a stubbed engine and file system."""
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parents[1]
source = (ROOT / 'source/src/game/modern_autosave.c').read_text()
source = source[source.index('#define AUTOSAVE_GENERATIONS'):]
header = (ROOT / 'source/src/game/modern_autosave.h').read_text()
harness = r'''
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <stdarg.h>
#include <strings.h>
#define TIG_MAX_PATH 260
#define OBJ_HANDLE_NULL 0
#define INTGAME_MODE_MAIN 0
typedef unsigned tig_timestamp_t;
typedef struct {char path[TIG_MAX_PATH];size_t size;} TigFileInfo;
typedef struct {unsigned count;TigFileInfo* entries;} TigFileList;
typedef struct {unsigned count;char** names;} GameSaveList;
typedef struct {int num;char* str;} MesFileEntry;
static char files[256][TIG_MAX_PATH];
static int file_count,write_count,rename_count,fail_rename,fail_save;
static int save_failure_messages;
static bool persistent=true;
static void SDL_Delay(int ms){assert(ms==25);}
static void mainmenu_ui_feedback_saving_failed(void){save_failure_messages++;}
static bool tutorial,network;
static bool tig_net_is_active(void){return network;}
static int settings,autosave_enabled=1,quick_saves=5,periodic_minutes,periodic_saves=4,arrival_enabled;
static int settings_get_value(int* store,const char* key){
 assert(store==&settings);
 if(!strcmp(key,MODERN_QUICK_SAVES_KEY))return quick_saves;
 if(!strcmp(key,MODERN_PERIODIC_MINUTES_KEY))return periodic_minutes;
 if(!strcmp(key,MODERN_PERIODIC_SAVES_KEY))return periodic_saves;
 if(!strcmp(key,MODERN_ARRIVAL_SAVES_KEY))return arrival_enabled;
 assert(!strcmp(key,MODERN_AUTOSAVE_KEY));return autosave_enabled;
}
static bool modern_tutorial_active(void){return tutorial;}
static bool reset_state,load_state,save_state,menu,worldmap,dialog,teleport,combat,dead,unconscious,armed;
static int mode,map_id=1;
static int64_t pc=1;
static unsigned now;
static void add_file(const char* name){assert(file_count<256);strcpy(files[file_count++],name);}
static int find_file(const char* name){for(int i=0;i<file_count;i++)if(!strcmp(files[i],name))return i;return -1;}
/* The only file contents the controller reads or writes: what it appends to a header. */
typedef struct {char path[TIG_MAX_PATH];unsigned char data[32];} Tail;
static Tail tails[256];
static int tail_count,fail_tail_write,fail_tail_close;
static Tail* find_tail(const char* path){for(int i=0;i<tail_count;i++)if(!strcmp(tails[i].path,path))return tails+i;return NULL;}
typedef struct {char path[TIG_MAX_PATH];bool end;} TigFile;
static TigFile* tig_file_fopen(const char* path,const char* mode){static TigFile file;assert(find_file(path)>=0 && (!strcmp(mode,"ab") || !strcmp(mode,"rb")));strcpy(file.path,path);file.end=false;return &file;}
static int tig_file_fseek(TigFile* file,int offset,int origin){assert(offset==-32 && origin==SEEK_END);file->end=true;return 0;}
static size_t tig_file_fwrite(const void* data,size_t size,size_t count,TigFile* file){assert(size==32 && count==1 && !find_tail(file->path) && tail_count<256);if(fail_tail_write)return 0;strcpy(tails[tail_count].path,file->path);memcpy(tails[tail_count++].data,data,32);return 1;}
static size_t tig_file_fread(void* data,size_t size,size_t count,TigFile* file){assert(size==32 && count==1 && file->end);Tail* tail=find_tail(file->path);if(tail)memcpy(data,tail->data,32);else memset(data,'x',32);return 1;}
static int tig_file_fclose(TigFile* file){(void)file;return fail_tail_close;}
static int tig_file_remove(const char* name){Tail* tail=find_tail(name);if(tail)*tail=tails[--tail_count];int i=find_file(name);if(i<0)return 1;memmove(files+i,files+i+1,(--file_count-i)*sizeof(files[0]));return 0;}
static int tig_file_rename(const char* old,const char* name){++rename_count;if(fail_rename && (rename_count==fail_rename || (persistent && rename_count>fail_rename)))return 1;int i=find_file(old);assert(i>=0);assert(find_file(name)<0);Tail* tail=find_tail(old);if(tail)strcpy(tail->path,name);strcpy(files[i],name);return 0;}
static void tig_file_list_create(TigFileList* list,const char* pattern){size_t n=strlen(pattern)-1;list->count=0;list->entries=calloc(256,sizeof(*list->entries));for(int i=0;i<file_count;i++)if(!strncmp(pattern,files[i],n)){list->entries[list->count].size=10;strcpy(list->entries[list->count++].path,files[i]+5);}}
static void tig_file_list_destroy(TigFileList* list){free(list->entries);}
static void gamelib_savelist_create(GameSaveList* list){list->count=0;list->names=calloc(256,sizeof(char*));for(int i=0;i<file_count;i++){size_t n=strlen(files[i]);if(!strncmp(files[i],"save\\Slot",9)&&n>4&&!strcmp(files[i]+n-4,".gsi")){list->names[list->count]=strdup(files[i]+5);list->names[list->count++][n-9]=0;}}}
static void gamelib_savelist_destroy(GameSaveList* list){for(unsigned i=0;i<list->count;i++)free(list->names[i]);free(list->names);}
static bool gamelib_delete(const char* name){char path[260];snprintf(path,sizeof(path),"save\\%s.gsi",name);if(tig_file_remove(path))return false;const char* extensions[]={".tfaf",".tfai",".bmp"};for(int i=0;i<3;i++){snprintf(path,sizeof(path),"save\\%.8s%s",name,extensions[i]);tig_file_remove(path);}return true;}
static bool gamelib_save(const char* name,const char* description){write_count++;char path[260];const char* extensions[]={".tfaf",".tfai",".bmp"};for(int i=0;i<3;i++){snprintf(path,sizeof(path),"save\\%s%s",name,extensions[i]);add_file(path);}snprintf(path,sizeof(path),"save\\%s%s.gsi",name,description);add_file(path);return !fail_save;}
static void mes_get_msg(int handle,MesFileEntry* entry){(void)handle;assert(entry->num==5056);entry->str="Enregistrement rapide";}
static int mainmenu_ui_mes_file(void){return 1;}
static bool gamelib_in_reset(void){return reset_state;}
static bool gamelib_in_load(void){return load_state;}
static bool gamelib_in_save(void){return save_state;}
static bool mainmenu_ui_is_active(void){return menu;}
static int intgame_mode_get(void){return mode;}
static bool wmap_ui_is_created(void){return worldmap;}
static bool dialog_ui_is_local_pc_in_dialog(void){return dialog;}
static bool teleport_is_teleporting(void){return teleport;}
static bool combat_turn_based_is_active(void){return combat;}
static int64_t player_get_local_pc_obj(void){return pc;}
#define OBJ_F_LOCATION 1
static int64_t location;
static int64_t obj_field_int64_get(int64_t obj,int field){assert(obj && field==OBJ_F_LOCATION);return location;}
typedef struct {int flags,x,y;} TigMouseState;
static int mouse_x;
static int tig_mouse_get_state(TigMouseState* state){state->x=mouse_x;return 0;}
typedef int64_t SDL_Time;
typedef struct {int year,month,day,hour,minute,second;} SDL_DateTime;
static bool SDL_GetCurrentTime(SDL_Time* time){*time=1;return true;}
static bool SDL_TimeToDateTime(SDL_Time time,SDL_DateTime* date,bool local){assert(time==1 && local);*date=(SDL_DateTime){2026,12,26,11,58,7};return true;}
#define SDL_strcasecmp strcasecmp
#define SDL_strncasecmp strncasecmp
static void modern_ui_save_label(bool quick,char* buffer,size_t capacity){snprintf(buffer,capacity,"%s",quick?"Quick save":"Checkpoint");}
static void modern_ui_arrival_label(const char* place,bool first,char* buffer,size_t capacity){snprintf(buffer,capacity,"%s - %s arrival",place,first?"first":"latest");}
static int map_current_map(void){return map_id;}
/* World map 1 is a line of tiles; the town map of Tarant (area 21) covers
 * tiles 768 to 1215, in whole sectors, and tile 5000 the mine (area 7), which has
 * no town map. Map 2 is a Tarant cellar, map 3 the mine and map 4 has no area. */
#define AREA_UNKNOWN 0
#define MAP_TYPE_START_MAP 1
#define OID_TYPE_GUID 2
typedef struct {unsigned char data[16];} TigGuid;
typedef struct {short type;union {TigGuid g;} d;} ObjectID;
static int hero=1,hero_type=OID_TYPE_GUID;
static bool mine_known=true;
static int area_lookups;
static ObjectID obj_get_id(int64_t obj){assert(obj);ObjectID id={.type=(short)hero_type};id.d.g.data[0]=(unsigned char)hero;return id;}
static int map_by_type(int type){assert(type==MAP_TYPE_START_MAP);return 1;}
static int64_t location_dist(int64_t a,int64_t b){return a>b?a-b:b-a;}
static int64_t sector_id_from_loc(int64_t loc){return loc/64;}
static int area_of_object(int64_t obj){assert(obj);area_lookups++;if(map_id==1)return location>=768 && location<1216?21:0;return map_id==2?21:map_id==3?7:0;}
static int area_get_nearest_known_area(int64_t loc,int64_t obj,int64_t range){assert(obj);return mine_known && location_dist(loc,5000)<=range?7:0;}
static char* area_get_name(int area){return area==21?"Tarant":area==7?"The Black Mountain Mines":NULL;}
static bool critter_is_dead(int64_t obj){(void)obj;return dead;}
static bool critter_is_unconscious(int64_t obj){(void)obj;return unconscious;}
static bool combat_critter_is_combat_mode_active(int64_t obj){(void)obj;return armed;}
static void tig_timer_now(unsigned* time){*time=now;}
static unsigned tig_timer_elapsed(unsigned time){return now-time;}
static bool busy;
static int deferred,wall_flushes;
static void wallcheck_flush(void){wall_flushes++;}
static bool sector_save_ready(void){assert(wall_flushes>0);wall_flushes--;return !busy;}
static void gamelib_save_log(const char* event,const char* detail){
 if(!strcmp(event,"autosave_deferred")){assert(!strcmp(detail,"sector_busy"));deferred++;}
}
static void tig_debug_printf(const char* fmt,...){(void)fmt;}
'''
defines = '#define _POSIX_C_SOURCE 200809L\n#include <stddef.h>\n#include <stdint.h>\n#include <stdbool.h>\n' + '\n'.join(re.findall(r'^#define MODERN_.*$', header, re.M)) + '\n' + re.search(r'typedef struct ModernSaveUsage.*?ModernSaveUsage;', header, re.S).group() + '\n'

CONTROLLER = defines + harness + source

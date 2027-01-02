#!/usr/bin/env python3
"""Check when arrival saves are made, what they replace and how they are named."""
from pathlib import Path
import os
import shlex
import subprocess
import tempfile

from autosave_fixture import CONTROLLER
from ui_utf8_fixture import SDL_UTF8_STUBS

ROOT = Path(__file__).resolve().parents[1]
CC = shlex.split(os.environ.get('CC', 'cc'))

tests = r'''
static int saves_named(const char* text){int count=0;for(int i=0;i<file_count;i++)if(!strncmp(files[i],"save\\SlotL",10) && !strcmp(files[i]+strlen(files[i])-4,".gsi") && strstr(files[i],text))count++;return count;}
static int arrivals(void){return saves_named("");}
static const char* slot_named(const char* text){static char slot[9];slot[0]=0;for(int i=0;i<file_count;i++)if(!strncmp(files[i],"save\\SlotL",10) && strstr(files[i],text)){memcpy(slot,files[i]+5,8);slot[8]=0;}return slot;}
static void wait(int seconds){for(int i=0;i<seconds*10;i++){now+=100;modern_autosave_tick();}}
static void stand(int map,int64_t tile){map_id=map;location=tile;wait(3);}
static void walk(int64_t to){while(location!=to){location+=location<to?1:-1;now+=100;modern_autosave_tick();}}
static void load_at(int map,int64_t tile){modern_autosave_reset();stand(map,tile);}
static void delete_named(const char* text){for(int i=0;i<file_count;i++)if(strstr(files[i],text)){char name[260];snprintf(name,sizeof(name),"%.*s",(int)strlen(files[i])-9,files[i]+5);assert(gamelib_delete(name));return;}assert(false);}
static void assert_complete(void){for(int i=0;i<file_count;i++){assert(strncmp(files[i],"save\\Mdrn",9));if(strncmp(files[i],"save\\SlotL",10) || strcmp(files[i]+strlen(files[i])-4,".gsi"))continue;assert(find_tail(files[i]));const char* ext[]={".tfaf",".tfai",".bmp"};for(int j=0;j<3;j++){char path[260];snprintf(path,sizeof(path),"%.13s%s",files[i],ext[j]);assert(find_file(path)>=0);}}}
static void fresh(int new_hero){file_count=tail_count=0;hero=new_hero;load_at(1,3000);assert(!arrivals());}

int main(void){
 autosave_enabled=0;arrival_enabled=1;now=1000000;
 assert(modern_arrival_is_slot("SlotL000Tarant") && modern_autosave_is_slot("SlotL000Tarant"));
 assert(!modern_arrival_is_slot("SlotQ000Quick") && !modern_arrival_is_slot(NULL));

 /* First arrival once, then one latest arrival replaced on every return. */
 fresh(1);
 stand(1,1000);assert(arrivals()==1 && saves_named("Tarant - first arrival")==1);assert_complete();
 wait(600);assert(arrivals()==1);
 char first[9],latest[9];strcpy(first,slot_named("first"));
 for(int visit=0;visit<4;visit++){
  strcpy(latest,slot_named("latest"));
  stand(1,3000);stand(1,1000);
  assert(arrivals()==2 && saves_named("Tarant - latest arrival")==1 && !strcmp(slot_named("first"),first));
  assert(strcmp(slot_named("latest"),latest));assert_complete();
 }
 /* The mine has its own pair, whether reached on the map or directly inside. */
 stand(1,5000);assert(arrivals()==3 && saves_named("Mines - first")==1);
 stand(3,10);assert(arrivals()==3);
 stand(1,3000);stand(1,5000);assert(arrivals()==4 && saves_named("Mines - latest")==1);

 /* Walking in and out at the edge, or through interiors, is one visit. */
 fresh(1);
 location=1250;wait(1);walk(1190);wait(3);assert(arrivals()==1);
 int writes=write_count;
 for(int i=0;i<10;i++){walk(1220);wait(2);walk(1195);wait(2);}
 for(int i=0;i<5;i++){stand(2,40);stand(1,1100);}
 walk(1320);wait(5);walk(1000);wait(3);assert(write_count==writes);
 /* An interior whose door is far outside the streets still belongs to the visit. */
 stand(2,40);stand(1,1500);stand(2,40);stand(1,1600);walk(1500);stand(2,40);assert(write_count==writes);
 stand(1,1500);walk(1700);wait(1);stand(2,40);assert(write_count==writes+1 && saves_named("latest")==1);
 /* Really going away and coming back on foot counts. */
 stand(1,1000);walk(1400);walk(1150);wait(3);assert(write_count==writes+2 && arrivals()==2);
 /* Reading the town map is limited to entering a sector. */
 area_lookups=0;wait(60);assert(area_lookups==0);

 /* An unknown place is not named before the hero knows it. */
 fresh(1);mine_known=false;stand(1,5000);assert(!arrivals());
 mine_known=true;wait(3);assert(saves_named("Mines - first")==1);

 /* A game loaded or started inside a town has not arrived there. */
 fresh(1);
 load_at(1,1000);assert(!arrivals());stand(2,40);stand(1,1000);assert(!arrivals());
 load_at(2,40);stand(1,1100);assert(!arrivals());
 /* A place visited before is first at the next visit. */
 stand(1,3000);stand(1,1000);assert(arrivals()==1 && saves_named("first")==1);
 load_at(1,1000);load_at(1,3000);stand(1,1000);assert(arrivals()==2 && saves_named("latest")==1);

 /* Another hero never replaces these, even with the same name. */
 strcpy(first,slot_named("first"));strcpy(latest,slot_named("latest"));
 hero=2;load_at(1,3000);stand(1,1000);assert(arrivals()==3 && saves_named("first")==2 && saves_named("latest")==1);
 for(int i=0;i<3;i++){stand(1,3000);stand(1,1000);assert(arrivals()==4);}
 hero=1;stand(1,3000);stand(1,1000);assert(arrivals()==4 && saves_named("first")==2 && saves_named("latest")==2);
 char path[260];snprintf(path,sizeof(path),"save\\%sTarant - first arrival.gsi",first);assert(find_file(path)>=0);
 snprintf(path,sizeof(path),"save\\%sTarant - latest arrival.gsi",latest);assert(find_file(path)<0);assert_complete();
 /* A save without a stamp is nobody's: it is neither replaced nor counted. */
 fresh(1);gamelib_save("SlotL000","Tarant - latest arrival");
 stand(1,1000);stand(1,3000);stand(1,1000);stand(1,3000);stand(1,1000);
 assert(arrivals()==3 && saves_named("latest")==2 && find_file("save\\SlotL000Tarant - latest arrival.gsi")>=0);
 fresh(1);hero_type=3;stand(1,1000);assert(!arrivals());hero_type=OID_TYPE_GUID;

 /* A deleted first arrival is not made again while the latest one exists. */
 fresh(1);stand(1,1000);stand(1,3000);stand(1,1000);
 delete_named("first arrival.gsi");stand(1,3000);stand(1,1000);assert(arrivals()==1 && saves_named("latest")==1);
 delete_named("latest arrival.gsi");stand(1,3000);stand(1,1000);assert(arrivals()==1 && saves_named("first")==1);

 /* No rotation touches them, and they touch no rotation. */
 fresh(1);autosave_enabled=1;
 gamelib_save("Slot0012","Manual");
 for(int i=0;i<10;i++){assert(modern_quick_save());modern_autosave_before_combat();}
 int others=file_count;
 stand(1,1000);stand(1,3000);stand(1,1000);stand(1,3000);stand(1,1000);
 assert(arrivals()==2 && file_count==others+8);
 for(int i=0;i<10;i++){assert(modern_quick_save());modern_autosave_before_combat();}
 periodic_minutes=5;for(int i=0;i<3600;i++){now+=1000;mouse_x++;modern_autosave_tick();}periodic_minutes=0;
 assert(arrivals()==2);assert_complete();
 char quick[260];assert(modern_quick_save_latest(quick,sizeof(quick)) && quick[4]=='Q');
 fresh(1);stand(1,1000);assert(!modern_quick_save_latest(quick,sizeof(quick)));
 autosave_enabled=0;

 /* Unsafe moments delay the save; it is made once they are over. */
 bool* guards[]={&menu,&dialog,&combat,&armed,&unconscious,&dead,&teleport,&worldmap,&load_state,&save_state};
 for(unsigned i=0;i<sizeof(guards)/sizeof(guards[0]);i++){
  fresh(1);location=1000;*guards[i]=true;wait(120);assert(!arrivals());
  *guards[i]=false;wait(3);assert(arrivals()==1);
 }
 /* Leaving before it is safe drops it; standing just outside only waits. */
 fresh(1);location=1190;combat=true;wait(5);walk(1220);combat=false;wait(20);assert(!arrivals());
 walk(1190);wait(1);assert(arrivals()==1);
 fresh(1);location=1190;combat=true;wait(5);walk(1500);combat=false;wait(20);assert(!arrivals());
 /* Neither the tutorial nor a network game makes any, and the place it ends in is no arrival. */
 bool* never[]={&tutorial,&network};
 for(int i=0;i<2;i++){fresh(1);*never[i]=true;stand(1,1000);stand(1,3000);stand(1,1000);*never[i]=false;wait(120);assert(!arrivals());}

 /* A failed save leaves the older one alone and is tried three times, a minute apart. */
 fresh(1);stand(1,1000);stand(1,3000);stand(1,1000);stand(1,3000);
 strcpy(latest,slot_named("latest"));
 for(int fault=0;fault<7;fault++){
  int before=file_count,messages=save_failure_messages;
  fail_save=fault==0;fail_tail_write=fault==1;fail_tail_close=fault==2;fail_rename=0;
  for(int attempt=0;attempt<3;attempt++){
   rename_count=0;fail_rename=fault>=3?fault-2:0;
   if(!attempt)stand(1,1000);else wait(60);
   assert(save_failure_messages==messages+attempt+1);
   assert(file_count==before && !strcmp(slot_named("latest"),latest));assert_complete();
  }
  wait(600);assert(save_failure_messages==messages+3);
  fail_save=fail_tail_write=fail_tail_close=fail_rename=0;stand(1,3000);
 }
 writes=write_count;fail_save=1;stand(1,1000);fail_save=0;wait(50);assert(write_count==writes+1);wait(10);
 assert(write_count==writes+2 && arrivals()==2 && strcmp(slot_named("latest"),latest));assert_complete();
 /* A copy left by an interrupted replacement goes with the next one. */
 {Tail* tail=NULL;for(int i=0;i<tail_count;i++)if(strstr(tails[i].path,"latest"))tail=tails+i;assert(tail);
  Tail copy=*tail;gamelib_save("SlotLZ00","Tarant - latest arrival");strcpy(copy.path,"save\\SlotLZ00Tarant - latest arrival.gsi");tails[tail_count++]=copy;}
 stand(1,3000);stand(1,1000);assert(arrivals()==2 && saves_named("latest")==1);

 /* Turned off: nothing is made, and turning it on in town is no arrival. */
 fresh(1);arrival_enabled=0;stand(1,1000);stand(1,3000);stand(1,1000);assert(!arrivals());
 arrival_enabled=1;wait(60);assert(!arrivals());stand(1,3000);stand(1,1000);assert(arrivals()==1);
 fresh(1);location=1000;combat=true;wait(3);arrival_enabled=0;wait(1);arrival_enabled=1;combat=false;wait(60);assert(!arrivals());
 puts("PASS: first and latest arrivals, edges and interiors, loading in town, separate heroes, rotations, unsafe moments, failures and the option");
}
'''

ui = ROOT / 'source/src/ui'
encoding = (ui / 'modern_encoding.h').read_text(encoding='utf-8')
encoding = encoding.replace('#include <SDL3/SDL.h>', '').replace('#include "game/text_encoding_selection.h"', '')
selection = (ROOT / 'source/src/game/text_encoding_selection.h').read_text(encoding='utf-8')
label = (ui / 'modern_arrival_label.inc').read_text(encoding='utf-8')
label_code = r'''
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>
#include <strings.h>
typedef uint16_t Uint16;
#define SDL_strcasecmp strcasecmp
#define SDL_arraysize(a) (sizeof(a)/sizeof((a)[0]))
static size_t SDL_strlcat(char* to,const char* from,size_t capacity){size_t used=strlen(to);assert(used+strlen(from)<capacity);strcat(to,from);return strlen(to);}
''' + SDL_UTF8_STUBS + selection + encoding + r'''
static bool french;
static GameTextEncoding floating_text_encoding(void){return game_encoding;}
static const char* modern_ui_translate(const char* fr,const char* en){return french?fr:en;}
''' + label + r'''
static void check(const char* place,bool first,const char* expected){char label[160];modern_ui_arrival_label(place,first,label,sizeof(label));if(strcmp(label,expected)){fprintf(stderr,"[%s] not [%s]\n",label,expected);assert(false);}assert(!strpbrk(label,"\\/:*?\"<>|"));}
static void plain(const char* place,const char* expected){char name[ARRIVAL_PLACE_LETTERS*4+4];arrival_place_text(place,true,name,sizeof(name));assert(!strcmp(name,expected));}
int main(void){
 GameTextEncoding encodings[]={GAME_TEXT_CP1252,GAME_TEXT_UTF8};
 for(int i=0;i<2;i++){
  game_encoding=encodings[i];
  check("Tarant",true,"Tarant - first arrival");check("Tarant",false,"Tarant - latest arrival");
  check("The Castle S'nel N'fa ",true,"The Castle S'nel N'fa - first arrival");
  check("Dernholm, capital of Cumbria",false,"Dernholm, capital of Cumbria - latest arrival");
  check("Secret Entrance to the Iron Clan",true,"Secret Entrance to the Iron Clan - first arrival");
  check("The Secret Entrance to the Iron Clan",false,"The Secret Entrance to the Ir... - latest arrival");
  check(" A/B\\C: \"D\" * <E>|? \t F ",true,"A B C D E F - first arrival");
 }
 french=true;game_encoding=GAME_TEXT_UTF8;
 check("Château de l’Été",true,"Château de l'Été - premier passage");
 /* Letters, not bytes, are counted, and none is cut in half. */
 char place[256]="",expected[256]="";
 for(int i=0;i<40;i++)strcat(place,"Ж");
 for(int i=0;i<29;i++)strcat(expected,"Ж");
 strcat(expected,"... - dernier passage");check(place,false,expected);
 game_encoding=GAME_TEXT_CP1252;check("Ch\xE2teau",false,"Ch\xE2teau - dernier passage");
 plain("Ch\xE2teau de l'\xC9t\xE9 \xC0 \xE7\xF4t\xFF","Chateau de l'Ete A coty");
 game_encoding=GAME_TEXT_CP1251;check("\xD2\xE0\xF0\xE0\xED\xF2",true,"\xD2\xE0\xF0\xE0\xED\xF2 - premier passage");
 puts("PASS: arrival names keep the kind visible, whole letters and safe file names in every encoding");
}
'''

# The controller saves in its own slots, and the load menu lists them by date
# among the player's own saves instead of in front of them.
gamelib = (ROOT / 'source/src/game/gamelib.c').read_text()
order = gamelib[gamelib.index('static bool gamelib_savelist_is_autosave('):gamelib.index('// 0x403DB0')]
order_code = r'''
#include <assert.h>
#include <ctype.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#define SDL_toupper toupper
typedef struct {const char* path;long modify_time;} GameSaveEntry;
static bool gamelib_savelist_sort_check_autosave;
static bool modern_arrival_is_slot(const char* name){return name[4]=='L';}
static bool modern_autosave_is_slot(const char* name){return strchr("AQPL",name[4])!=NULL;}
''' + order + r'''
int main(void){
 GameSaveEntry quick={"SlotQ000Quick",1},manual={"Slot0001Manual",5},old={"SlotL000Tarant",2},recent={"SlotL001Tarant",9};
 gamelib_savelist_sort_check_autosave=true;
 assert(game_save_entry_compare_by_date(&quick,&recent)<0 && game_save_entry_compare_by_date(&manual,&quick)>0);
 assert(game_save_entry_compare_by_date(&manual,&old)<0 && game_save_entry_compare_by_date(&recent,&manual)<0);
 gamelib_savelist_sort_check_autosave=false;
 assert(game_save_entry_compare_by_date(&recent,&quick)<0);
 puts("PASS: arrival saves are listed by date with manual saves");
}
'''

for name, code in (('controller', CONTROLLER + tests), ('label', label_code), ('order', order_code)):
    with tempfile.TemporaryDirectory(prefix='arcanum-arrival-' + name + '-') as folder:
        source = Path(folder) / 'test.c'
        source.write_text(code, encoding='utf-8')
        subprocess.run([*CC, '-std=c17', '-Wall', '-Wextra', '-Werror', '-Wno-unused-function',
                        str(source), '-o', str(Path(folder) / 'test')], check=True)
        subprocess.run([str(Path(folder) / 'test')], check=True)

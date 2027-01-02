#!/usr/bin/env python3
"""Run the autosave controller against an engine/filesystem fault-injection harness."""
from pathlib import Path
import os
import subprocess
import tempfile

from autosave_fixture import CONTROLLER

ROOT = Path(__file__).resolve().parents[1]
tests = r'''
static int kind_count(char letter){int count=0;for(int i=0;i<file_count;i++){size_t n=strlen(files[i]);if(n>4 && !strcmp(files[i]+n-4,".gsi") && !strncmp(files[i],"save\\Slot",9) && files[i][9]==letter)count++;}return count;}
static void play(int seconds){for(int i=0;i<seconds;i++){now+=1000;if(i%2)location++;else mouse_x++;modern_autosave_tick();}}
static int autosaves(void){GameSaveList saves;int count=0;gamelib_savelist_create(&saves);for(unsigned i=0;i<saves.count;i++)if(modern_autosave_is_slot(saves.names[i]))count++;gamelib_savelist_destroy(&saves);return count;}
static void assert_complete(void){GameSaveList saves;gamelib_savelist_create(&saves);for(unsigned i=0;i<saves.count;i++){char path[260];const char* ext[]={".tfaf",".tfai",".bmp"};for(int j=0;j<3;j++){snprintf(path,sizeof(path),"save\\%.8s%s",saves.names[i],ext[j]);assert(find_file(path)>=0);}}gamelib_savelist_destroy(&saves);}
int main(void){
 assert(!modern_autosave_is_slot("SlotAutoAuto-Save"));assert(!modern_autosave_is_slot("Slot0001Manual"));assert(!modern_autosave_is_slot("SlotA"));assert(modern_autosave_is_slot("SlotA001Label"));
 gamelib_save("Slot0012","Manual");int manual_files=file_count;write_count=0;
 for(int i=0;i<8;i++){modern_autosave_reset();modern_autosave_before_map_change();assert(autosaves()==(i<3?i+1:3));assert_complete();}
 assert(find_file("save\\Slot0012Manual.gsi")>=0);assert(file_count==manual_files+12);
 assert(save_failure_messages==0);
 for(int fail=0;fail<=4;fail++){
  char snapshot[256][TIG_MAX_PATH];int old_count=file_count;memcpy(snapshot,files,sizeof(files));fail_save=fail==0;fail_rename=fail;rename_count=0;
  modern_autosave_before_map_change();assert(file_count==old_count);for(int i=0;i<old_count;i++)assert(find_file(snapshot[i])>=0);assert_complete();
 }
 assert(save_failure_messages==5);
 persistent=false;
 for(int fail=1;fail<=4;fail++){
  fail_rename=fail;rename_count=0;modern_autosave_before_map_change();
  assert(rename_count==5 && save_failure_messages==5 && autosaves()==3);assert_complete();
 }
 fail_save=fail_rename=0;
 {int count=write_count;modern_autosave_after_combat();modern_autosave_before_combat();assert(write_count==count+1);assert_complete();now+=1000;modern_autosave_tick();assert(write_count==count+1);}
 bool* guards[]={&tutorial,&reset_state,&load_state,&save_state,&menu,&worldmap,&dialog,&teleport,&combat,&dead,&unconscious,&armed};
 for(unsigned i=0;i<sizeof(guards)/sizeof(guards[0]);i++){int count=write_count;*guards[i]=true;modern_autosave_before_map_change();modern_autosave_before_combat();assert(write_count==count);*guards[i]=false;}
 int count=write_count;pc=0;modern_autosave_before_map_change();pc=1;mode=1;modern_autosave_before_map_change();mode=0;assert(write_count==count);
 modern_autosave_after_combat();modern_autosave_tick();assert(write_count==count);now+=1000;menu=true;modern_autosave_tick();assert(write_count==count);menu=false;modern_autosave_tick();assert(write_count==count+1);modern_autosave_tick();assert(write_count==count+1);
 modern_autosave_after_combat();modern_autosave_reset();now+=1000;modern_autosave_tick();assert(write_count==count+1);
 load_state=true;modern_autosave_after_combat();load_state=false;now+=1000;modern_autosave_tick();assert(write_count==count+1);
 {
  int writes=write_count,renames=rename_count,old_count=file_count;
  modern_autosave_after_combat();tutorial=true;now+=1000;
  modern_autosave_before_combat();modern_autosave_before_map_change();modern_autosave_after_combat();modern_autosave_tick();
  assert(write_count==writes && rename_count==renames && file_count==old_count);
  tutorial=false;modern_autosave_tick();assert(write_count==writes);
  modern_autosave_before_map_change();assert(write_count==writes+1);assert_complete();
 }
 {
  int writes=write_count,renames=rename_count,old_count=file_count;
  modern_autosave_after_combat();autosave_enabled=0;modern_autosave_reset();
  modern_autosave_before_combat();modern_autosave_before_map_change();modern_autosave_after_combat();
  now+=1000;modern_autosave_tick();
  assert(write_count==writes && rename_count==renames && file_count==old_count);
  autosave_enabled=1;modern_autosave_tick();assert(write_count==writes);
  modern_autosave_after_combat();autosave_enabled=0;modern_autosave_tick();
  autosave_enabled=1;now+=1000;modern_autosave_tick();assert(write_count==writes);
  autosave_enabled=0;assert(gamelib_save("Slot0013","Manual while disabled"));writes++;
  autosave_enabled=1;
  modern_autosave_before_map_change();assert(write_count==writes+1);assert_complete();
 }
 /* Quick saves rotate on their own, may be made in combat, and shrink with the setting. */
 {
  char newest[260];int automatic=autosaves();
  combat=true;
  for(int i=0;i<9;i++){assert(modern_quick_save());assert(kind_count('Q')==(i<5?i+1:5));assert_complete();}
  combat=false;
  assert(find_file("save\\SlotQ008Quick save 261226-115807.gsi")>=0 && find_file("save\\SlotQ003Quick save 261226-115807.gsi")<0);
  assert(autosaves()==automatic+5 && kind_count('A')==3);
  int before=file_count,messages=save_failure_messages;fail_save=1;assert(!modern_quick_save());fail_save=0;
  assert(file_count==before && save_failure_messages==messages+1);assert_complete();
  quick_saves=2;assert(modern_quick_save() && kind_count('Q')==2);
  quick_saves=0;assert(modern_saves_kept(MODERN_QUICK_SAVES_KEY)==1);
  quick_saves=999;assert(modern_saves_kept(MODERN_QUICK_SAVES_KEY)==MODERN_SAVES_KEPT_MAX && MODERN_SAVES_KEPT_MAX==50);
  quick_saves=5;autosave_enabled=0;assert(modern_quick_save() && kind_count('Q')==3);autosave_enabled=1;
  strcpy(newest,"SlotQ00ALabel");assert(modern_autosave_is_slot(newest));assert(modern_autosave_is_slot("SlotP001Label"));
  assert(!modern_autosave_is_slot(NULL));
 }
 /* F8 loads the player's own quick save, whatever was saved after it. */
 {
  char kept[256][TIG_MAX_PATH],latest[260]="";int kept_count=file_count;memcpy(kept,files,sizeof(files));
  file_count=0;gamelib_save("Slot0012","Manual");modern_autosave_before_map_change();gamelib_save("SlotP000","Checkpoint");
  assert(!modern_quick_save_latest(latest,sizeof(latest)) && !*latest);
  gamelib_save("SlotAuto","Auto-Save");assert(modern_quick_save_latest(latest,sizeof(latest)) && !strcmp(latest,"SlotAutoAuto-Save"));
  assert(modern_quick_save() && modern_quick_save());modern_autosave_before_combat();gamelib_save("SlotP001","Checkpoint");
  assert(modern_quick_save_latest(latest,sizeof(latest)) && !strncmp(latest,"SlotQ001",8));
  file_count=0;gamelib_save("SlotQ000","New");gamelib_save("SlotQZZZ","Old");
  assert(modern_quick_save_latest(latest,sizeof(latest)) && !strcmp(latest,"SlotQ000New"));
  memcpy(files,kept,sizeof(files));file_count=kept_count;
 }
 /* Periodic saves count played time only. */
 {
  assert(modern_periodic_minutes_step(0,-1)==0 && modern_periodic_minutes_step(0,1)==5);
  assert(modern_periodic_minutes_step(15,1)==20 && modern_periodic_minutes_step(15,-1)==10 && modern_periodic_minutes_step(60,1)==60);
  assert(modern_periodic_minutes_step(7,1)==10 && modern_periodic_minutes_step(7,-1)==5);
  periodic_minutes=15;autosave_enabled=0;modern_autosave_reset();
  play(1);play(15*60-1);assert(kind_count('P')==0);play(1);assert(kind_count('P')==1);assert_complete();
  play(15*60);assert(kind_count('P')==2);
  now+=5*3600*1000u;play(1);assert(kind_count('P')==2);          /* a long stall is not play */
  modern_autosave_reset();play(1);
  for(int i=0;i<3*3600;i++){now+=1000;modern_autosave_tick();}      /* nobody at the keyboard */
  assert(kind_count('P')==2);
  play(15*60);assert(kind_count('P')==3);
  combat=true;play(20*60);assert(kind_count('P')==3);combat=false;  /* due saves wait for safety */
  play(1);assert(kind_count('P')==4);
  int quick=kind_count('Q'),events=kind_count('A');
  play(3*15*60);assert(kind_count('P')==4 && kind_count('Q')==quick && kind_count('A')==events);assert_complete();
  int writes=write_count;fail_save=1;play(15*60);assert(write_count==writes+1);play(59);assert(write_count==writes+1);
  play(1);assert(write_count==writes+2);fail_save=0;play(60);assert(write_count==writes+3 && kind_count('P')==4);assert_complete();
  tutorial=true;play(30*60);tutorial=false;network=true;play(30*60);network=false;play(1);assert(write_count==writes+3);
  periodic_minutes=0;play(3600);assert(write_count==writes+3);
  autosave_enabled=1;
 }
 {
  ModernSaveUsage usage;modern_save_usage(&usage);
  GameSaveList saves;gamelib_savelist_create(&saves);
  assert(usage.saves==saves.count && usage.bytes==10ull*file_count && usage.largest==40);gamelib_savelist_destroy(&saves);
  /* A slot can keep a header from an earlier name: still one save. */
  unsigned int before=usage.saves;add_file("save\\Slot0012Renamed.gsi");modern_save_usage(&usage);
  assert(find_file("save\\Slot0012Manual.gsi")>=0 && usage.saves==before && usage.bytes==10ull*file_count && usage.largest==50);file_count--;
 }
 {
  int writes=write_count;
  busy=true;modern_autosave_before_combat();assert(write_count==writes && deferred==1);
  now+=1000;modern_autosave_tick();assert(write_count==writes && deferred==1);
  busy=false;combat=true;now+=1000;modern_autosave_tick();assert(write_count==writes);
  combat=false;modern_autosave_tick();modern_autosave_tick();assert(write_count==writes+1);assert_complete();
  busy=true;modern_autosave_before_map_change();assert(deferred==2);
  modern_autosave_reset();busy=false;now+=1000;modern_autosave_tick();assert(write_count==writes+1);
 }
 file_count=0;gamelib_save("SlotAZZY","Tail");gamelib_save("SlotAZZZ","Tail");modern_autosave_before_map_change();modern_autosave_before_map_change();assert(autosaves()==3);assert(find_file("save\\SlotAZZYTail.gsi")<0);assert(find_file("save\\SlotAZZZTail.gsi")>=0);assert_complete();
 puts("PASS: independent quick, periodic and event rotation, played-time clock, disk usage, wrap, manual preservation, save/rename failures, safe-state guards, immediate pre-combat save, deferred combat and load/reset cancellation");
}
'''
with tempfile.TemporaryDirectory(prefix='arcanum-autosave-') as folder:
    directory = Path(folder)
    (directory / 'test.c').write_text(CONTROLLER + tests)
    subprocess.run([os.environ.get('CC', 'cc'), '-std=c17', '-Wall', '-Wextra', '-Werror', str(directory / 'test.c'), '-o', str(directory / 'test')], check=True)
    subprocess.run([str(directory / 'test')], check=True)

archive_source = (ROOT / 'source/first_party/tig/src/file.c').read_text()
start = archive_source.index('bool tig_file_archive_native(const char* dst, const char* src)\n{')
archive_body = archive_source[start:archive_source.index('// 0x', start)]
archive_harness = r'''
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#define TIG_MAX_PATH 260
#define SDL_snprintf snprintf
typedef int TigFile;
static int handles[2],opened,closed,removed,fail_close;
static bool tig_file_is_directory(const char* path){(void)path;return true;}
static TigFile* tig_file_fopen_native(const char* path,const char* mode){(void)path;(void)mode;return &handles[opened++];}
static bool tig_file_archive_worker_native(const char* src,TigFile* index,TigFile* data){(void)src;(void)index;(void)data;return true;}
static int tig_file_fwrite(const void* p,int size,int count,TigFile* stream){(void)p;(void)size;(void)count;(void)stream;return 1;}
static int tig_file_fclose(TigFile* stream){(void)stream;return ++closed==fail_close?-1:0;}
static int tig_file_remove_native(const char* path){(void)path;removed++;return 0;}
'''
archive_tests = r'''
int main(void){for(int i=0;i<3;i++){opened=closed=removed=0;fail_close=i;bool success=tig_file_archive_native("staged","current");assert(success==(i==0));assert(opened==2&&closed==2);assert(removed==(i==0?0:2));}puts("PASS: archive buffered-close failures are reported and both streams closed");}
'''
start = archive_source.index('bool tig_file_archive_worker_native(const char* path, TigFile* index_stream, TigFile* data_stream)\n{')
worker_body = archive_source[start:archive_source.index('// 0x', start)]
worker_harness = r'''
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#include <string.h>
#define TIG_MAX_PATH 260
#define TIG_FILE_ATTRIBUTE_SUBDIR 1
typedef int TigFile;
typedef struct { int attributes; size_t size; const char* path; } Entry;
typedef struct { unsigned count; Entry* entries; } TigFileList;
static int fault,lists,streams,copied;
static Entry entry={0,42,"data.sav"};
static void compat_join_path(char* out,size_t n,const char* dir,const char* leaf){snprintf(out,n,"%s/%s",dir,leaf);}
static void tig_file_list_create_native(TigFileList* list,const char* pattern){
 assert(*pattern);list->entries=&entry;list->count=1;lists++;
}
static void tig_file_list_destroy(TigFileList* list){assert(list->entries==&entry);lists--;}
static int tig_file_fwrite(const void* p,int n,int count,TigFile* f){assert(p&&n&&f);return fault==1?0:count;}
static int tig_file_fputs(const char* s,TigFile* f){assert(*s&&f);return fault==2?-1:0;}
static TigFile* tig_file_fopen(const char* p,const char* mode){
 assert(*p&&!strcmp(mode,"rb"));if(fault==3)return NULL;streams++;return &streams;
}
static int tig_file_filelength(TigFile* f){assert(f);return fault==4?41:(int)entry.size;}
static bool copy_file_stream_size(TigFile* out,TigFile* in,size_t n){
 assert(out&&in&&n==entry.size);copied++;return fault!=5;
}
static int tig_file_fclose(TigFile* f){assert(f);streams--;return fault==6?-1:0;}
'''
worker_tests = r'''
int main(void){
 int index=0,data=0;
 for(fault=0;fault<=6;fault++){
  copied=0;
  assert(tig_file_archive_worker_native("Current",&index,&data)==(fault==0));
  assert(!lists&&!streams);
  assert(copied==(fault==0||fault>=5));
 }
 fault=copied=0;entry.size=0;
 assert(tig_file_archive_worker_native("Current",&index,&data)&&!copied&&!lists&&!streams);
 puts("PASS: archive failures release lists and streams, reject size changes and preserve empty files");
}
'''
menu_source = (ROOT / 'source/src/ui/mainmenu_ui.c').read_text()
start = menu_source.index('    if (v1 > 0 && modern_autosave_is_slot(')
menu_body = menu_source[start:menu_source.index('    sub_542200();', start)]
menu_harness = r'''
#include <assert.h>
#include <stdbool.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
static struct {unsigned count;const char* names[5];} mainmenu_ui_gsl;
static char mainmenu_ui_textedit_buffer[128];
static bool modern_autosave_is_slot(const char* name){return !strncmp(name,"SlotA00",7);}
static bool mainmenu_ui_confirm(int num){(void)num;return false;}
static bool choose(int v1,char* output){char fname[128];const char* name;int num;
'''
menu_tests = r'''
strcpy(output,name);return true;}
int main(void){char output[128];mainmenu_ui_gsl.count=5;mainmenu_ui_gsl.names[0]="SlotA002Auto";mainmenu_ui_gsl.names[1]="SlotA001Auto";mainmenu_ui_gsl.names[2]="SlotAutoAuto-Save";mainmenu_ui_gsl.names[3]="Slot0010123";mainmenu_ui_gsl.names[4]="Slot0009Manual";
assert(choose(0,output)&&!strcmp(output,"Slot0011"));assert(choose(1,output)&&!strcmp(output,"Slot0011"));assert(choose(5,output)&&!strcmp(output,"Slot0009"));mainmenu_ui_gsl.count=2;assert(choose(0,output)&&!strcmp(output,"Slot0000"));puts("PASS: manual allocation ignores every autosave and preserves four-digit slot IDs");}
'''
for label, code in [('worker', worker_harness + worker_body + worker_tests), ('archive', archive_harness + archive_body + archive_tests), ('menu', menu_harness + menu_body + menu_tests)]:
    with tempfile.TemporaryDirectory(prefix='arcanum-autosave-' + label + '-') as folder:
        directory = Path(folder)
        (directory / 'test.c').write_text(code)
        subprocess.run([os.environ.get('CC', 'cc'), '-std=c17', '-Wall', '-Wextra', '-Werror', str(directory / 'test.c'), '-o', str(directory / 'test')], check=True)
        subprocess.run([str(directory / 'test')], check=True)

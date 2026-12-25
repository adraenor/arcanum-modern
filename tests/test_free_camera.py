#!/usr/bin/env python3
"""Exercise smooth edge advances, zero-duration parity and manual ownership."""
from pathlib import Path
import os,shlex,subprocess,tempfile
root=Path(__file__).resolve().parents[1]
harness=r'''
#include <assert.h>
#include <limits.h>
#include <string.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <errno.h>
#include <math.h>
typedef uint64_t Uint64;
enum {OBJ_F_LOCATION,OBJ_F_OFFSET_X,OBJ_F_OFFSET_Y};
static bool follow_camera,allowed=true,menu_suspended,slide,tactical;
static int64_t selected=1,dx[3],dy[3],origin_x,origin_y;
static int width=1600,height=900,pans,invalidations;
static bool refuse_all,refuse_middle;
static int64_t accepted_x,accepted_y;
static Uint64 now=1000;
static Uint64 SDL_GetTicks(void){return now;}
static int64_t follow_control_actor(void){return selected;}
static bool obj_handle_is_valid(int64_t actor){return actor>0&&actor<3;}
static bool world_zoom_allowed(void){return allowed;}
static bool slide_ui_is_active(void){return slide;}
static bool tactical_active(void){return tactical;}
static int hrp_iso_window_width_get(void){return width;}
static int hrp_iso_window_height_get(void){return height;}
static int64_t obj_field_int64_get(int64_t actor,int field){(void)field;return actor;}
static int obj_field_int32_get(int64_t actor,int field){(void)actor;(void)field;return 0;}
static void location_calc_dist_from_screen_center(int64_t actor,int64_t* x,int64_t* y){*x=dx[actor];*y=dy[actor];}
static void location_origin_get(int64_t* x,int64_t* y){*x=origin_x;*y=origin_y;}
static bool location_origin_can_scroll(int64_t x,int64_t y){
 return !refuse_all && (!refuse_middle || (origin_x+x==accepted_x && origin_y+y==accepted_y));
}
static void location_origin_scroll(int64_t x,int64_t y){if(!location_origin_can_scroll(x,y))return;origin_x+=x;origin_y+=y;for(int i=1;i<3;i++){dx[i]-=x;dy[i]-=y;}pans++;}
static void scroll_by(int64_t x,int64_t y){location_origin_scroll(x,y);}
static void iso_invalidate_rect(void* rect){assert(!rect);invalidations++;}
''' +(root/'source/src/ui/modern_free_camera.inc').read_text()

# Original immediate-advance assertions: duration zero preserves the endpoints.
legacy_main=r'''
int main(void){
 dx[1]=100;dy[1]=100;modern_free_camera_keep_visible(1);assert(!pans);
 dx[1]=700;dy[1]=-400;modern_free_camera_keep_visible(1);
 assert(pans==1&&origin_x==1020&&origin_y==-535);assert(dx[1]==-320&&dy[1]==135);
 for(int i=0;i<10;i++){now+=100;modern_free_camera_keep_visible(1);}assert(pans==1);
 selected=2;dx[2]=-800;dy[2]=400;
 modern_free_camera_keep_visible(1);assert(pans==1);
 modern_free_camera_keep_visible(2);assert(pans==2&&dx[2]==320&&dy[2]==-135);
 width=3840;height=2160;dx[2]=1700;dy[2]=-900;
 modern_free_camera_keep_visible(2);assert(dx[2]==-768&&dy[2]==324);
 width=800;height=600;dx[2]=-350;dy[2]=250;
 modern_free_camera_keep_visible(2);assert(dx[2]==160&&dy[2]==-90);
 width=1600;height=900;selected=1;dx[1]=700;dy[1]=200;
 int before=pans;modern_free_camera_keep_visible(1);assert(pans==before+1&&dx[1]==-320&&dy[1]==-135);
 /* Suppressed contexts must never schedule or apply a delayed translation. */
 for(int context=0;context<5;context++){
  dx[1]=700;
  if(context==0)follow_camera=true;
  if(context==1)allowed=false;
  if(context==2)menu_suspended=true;
  if(context==3)slide=true;
  if(context==4)tactical=true;
  before=pans;modern_free_camera_keep_visible(1);assert(pans==before);
  follow_camera=false;allowed=true;menu_suspended=slide=tactical=false;
 }
 FILE* f=fopen("ArcanumModern/free-camera.log","wb");assert(f);fseek(f,1024*1024-1,SEEK_SET);fputc('x',f);fclose(f);now+=2000;
 for(int i=0;i<100;i++){errno=EDOM;free_camera_log("jump",1,700,400,800,600,860,490,1,0);assert(errno==EDOM);}
 puts("PASS: immediate broad advances, no repeated edge nudges, diagonal lookahead, actor selection, zoom, context isolation and bounded diagnostics");
}

'''

glide_main=r"""
static void reset(int w,int h){
 memset(&free_camera_motion,0,sizeof(free_camera_motion));
 follow_camera=menu_suspended=slide=tactical=false;allowed=true;
 refuse_all=refuse_middle=false;selected=1;width=w;height=h;
 dx[1]=dy[1]=dx[2]=dy[2]=origin_x=origin_y=0;pans=invalidations=0;
 now+=2000;modern_free_camera_tick();
}
static void pose(int64_t x,int64_t y){dx[selected]=x-origin_x;dy[selected]=y-origin_y;}
static void tick(unsigned dt){now+=dt;modern_free_camera_tick();}
static void start(void){pose(width*35/100+32,0);modern_free_camera_keep_visible(selected);assert(free_camera_motion.moving);}
static void complete(void){tick(250);assert(!free_camera_motion.moving);}
static int64_t shift(int64_t d,int dim,int ahead){return d>dim/10?d+ahead:d < -dim/10?d-ahead:0;}

/* Compare every endpoint with the old instantaneous rule using the authored
 * 80-pixel horizontal tile path from the preflight. */
static void long_run(int w,int h,int expected){
 reset(w,h);int count=0;int64_t oracle=0,max_step=0,max_advance=0;
 for(int n=1;n<=200;n++){
  int64_t world=n*80,relative=world-oracle;
  pose(world,0);
  bool crossing=llabs(relative)>w*35/100;
  if(crossing){int64_t advance=shift(relative,w,w/5);oracle+=advance;count++;if(llabs(advance)>max_advance)max_advance=llabs(advance);}
  assert(!crossing || !free_camera_motion.moving); /* zero retargets on ordinary route */
  modern_free_camera_keep_visible(1);
  if(crossing){assert(free_camera_motion.moving&&free_camera_motion.end_x==oracle);}
  for(int j=0;j<5;j++){int64_t before=origin_x;tick(20);int64_t step=llabs(origin_x-before);if(step>max_step)max_step=step;}
 }
 complete();
 assert(count==expected&&origin_x==oracle&&origin_y==0&&max_step<max_advance);
 printf("normal %dx%d 200 tiles advances=%d endpoint=%lld max_step=%lld max_advance=%lld\n",w,h,count,(long long)origin_x,(long long)max_step,(long long)max_advance);
}
static void late_frame(void){
 reset(1280,800);start();int64_t end=free_camera_motion.end_x;tick(400);
 assert(!free_camera_motion.moving&&origin_x==end);
}
static void override(void){
 reset(1280,800);start();tick(100);assert(free_camera_motion.moving);
 location_origin_scroll(-1000,0);int64_t external=origin_x;tick(1);
 assert(!free_camera_motion.moving&&free_camera_motion.held&&origin_x==external);
 pose(900,0);modern_free_camera_keep_visible(1);tick(300);
 assert(!free_camera_motion.moving&&origin_x==external);
 pose(external,0);tick(1);assert(!free_camera_motion.held);
 pose(external+480,0);modern_free_camera_keep_visible(1);assert(free_camera_motion.moving);
 reset(1280,800);location_origin_scroll(-600,0);external=origin_x;
 pose(80,0);modern_free_camera_keep_visible(1);
 assert(free_camera_motion.held&&origin_x==external);
 pose(160,0);modern_free_camera_keep_visible(1);assert(origin_x==external&&!free_camera_motion.moving);
 pose(external,0);tick(1);assert(!free_camera_motion.held);
 pose(external+480,0);modern_free_camera_keep_visible(1);assert(free_camera_motion.moving);
 reset(1280,800);location_origin_scroll(-100,0);pose(80,0);
 modern_free_camera_keep_visible(1);assert(!free_camera_motion.held&&!free_camera_motion.moving);
}
static void selection(void){
 reset(1280,800);location_origin_scroll(-600,0);modern_free_camera_tick();assert(free_camera_motion.held);
 selected=2;location_origin_scroll(600,0);pose(0,0);modern_free_camera_keep_visible(2);
 assert(!free_camera_motion.held&&!free_camera_motion.moving);
 pose(480,0);modern_free_camera_keep_visible(2);assert(free_camera_motion.moving);
 reset(1280,800);start();tick(80);selected=2;pose(origin_x-480,0);
 modern_free_camera_keep_visible(2);assert(!free_camera_motion.held&&free_camera_motion.moving&&free_camera_motion.actor==2);
}
static void edges(void){
 reset(1280,800);refuse_all=true;pose(480,0);modern_free_camera_keep_visible(1);
 assert(!free_camera_motion.moving&&!free_camera_motion.held&&origin_x==0);
 refuse_all=false;pose(560,0);modern_free_camera_keep_visible(1);assert(free_camera_motion.moving);
 accepted_x=free_camera_motion.end_x;accepted_y=free_camera_motion.end_y;refuse_middle=true;tick(100);
 assert(!free_camera_motion.moving&&origin_x==accepted_x&&!free_camera_motion.held);
}
static void suppress(int which,bool value){
 if(which==0)follow_camera=value;
 if(which==1)allowed=!value;
 if(which==2)menu_suspended=value;
 if(which==3)slide=value;
 if(which==4)tactical=value;
}
static void contexts(void){
 for(int i=0;i<5;i++){
  reset(1280,800);suppress(i,true);pose(480,0);modern_free_camera_keep_visible(1);
  assert(!free_camera_motion.moving&&origin_x==0);
  suppress(i,false);start();tick(80);int64_t before=origin_x;suppress(i,true);tick(1);
  assert(!free_camera_motion.moving&&origin_x==before);
  suppress(i,false);tick(500);assert(!free_camera_motion.moving&&origin_x==before);
 }
 reset(1280,800);start();tick(80);int64_t before=origin_x;width=1920;height=1080;tick(1);
 assert(!free_camera_motion.moving&&origin_x==before);tick(500);assert(origin_x==before);
}
static void whole_and_middle_tile(void){
 reset(1280,800);pose(1500,0);modern_free_camera_keep_visible(1);
 assert(!free_camera_motion.moving&&origin_x==1756&&invalidations==1);
 reset(1280,800);start();int64_t end=free_camera_motion.end_x;
 pose(560,0);modern_free_camera_keep_visible(1);
 assert(free_camera_motion.moving&&free_camera_motion.end_x==end);
 complete();assert(origin_x==end);
}
static void logs(void){
 reset(1280,800);remove("ArcanumModern/free-camera.log");start();tick(100);tick(50);tick(100);
 FILE* f=fopen("ArcanumModern/free-camera.log","rb");assert(f);char line[1024];assert(fgets(line,sizeof(line),f));
 assert(strstr(line,"event=glide")&&strstr(line,"frames=3 duration_ms=250"));assert(!fgets(line,sizeof(line),f));fclose(f);
}
/* 15a-h: same deterministic events for real duration-zero and glide builds.
 * Transcript records accepted endpoints; compare the executable outputs. */
static void bounded(void){
 if(free_camera_motion.moving){
  assert(llabs(free_camera_motion.end_x-origin_x)<width);
  assert(llabs(free_camera_motion.end_y-origin_y)<height);
 }
}
static void fast_overlap(bool same_frame){
 reset(1280,800);
 int crossings=0,retargets=0,jumps=0;
 int64_t previous_end=0,max_tick=0,oracle=0;
 Uint64 base=now,last_start=now;
 for(int n=1;n<=200;n++){
  Uint64 event=base+(same_frame?0:n*10);
  if(!same_frame){
   Uint64 frame=base+((n-1)*10/16+1)*16;
   for(;frame<=event;frame+=16){
    if(frame<=now)continue;
    int64_t before=origin_x;now=frame;modern_free_camera_tick();
    int64_t step=llabs(origin_x-before);assert(step<width);if(step>max_tick)max_tick=step;bounded();
   }
  }
  now=event;int64_t world=n*80,relative=world-oracle;pose(world,0);
  bool crossing=llabs(relative)>width*35/100;
  int64_t before=origin_x;bool moving=free_camera_motion.moving;
  if(crossing){oracle+=shift(relative,width,width/5);crossings++;last_start=now;}
  modern_free_camera_keep_visible(1);
  int64_t end=free_camera_motion.moving?free_camera_motion.end_x:origin_x;
  assert(end==oracle);bounded();
  assert(free_camera_motion.last_x==origin_x&&free_camera_motion.last_y==origin_y);
  assert(!free_camera_motion.held); /* own immediate moves are not manual pans */
  assert(llabs(world-end)<=width*35/100);
  if(crossing){
   assert(end!=previous_end);previous_end=end;
   printf("endpoint %lld,%lld\n",(long long)end,(long long)origin_y);
   if(moving)retargets++;
   if(FREE_CAMERA_ADVANCE_MS!=0){
    if(origin_x!=before){assert(llabs(end-before)>=width);jumps++;}
    else assert(free_camera_motion.moving&&free_camera_motion.started==now);
   }
  }else assert(origin_x==before);
 }
 /* 15h: no tick intervenes inside this batch. Step 7 may move repeatedly;
  * only the final logical state is available to the following frame tick. */
 if(same_frame){
  assert(now==base);
  if(FREE_CAMERA_ADVANCE_MS!=0)assert(jumps==11&&retargets==11);
 }
 if(FREE_CAMERA_ADVANCE_MS!=0){
  while(now<last_start+250){
   int64_t before=origin_x;Uint64 next=base+((now-base)/16+1)*16;
   now=next>last_start+250?last_start+250:next;modern_free_camera_tick();
   int64_t step=llabs(origin_x-before);assert(step<width);if(step>max_tick)max_tick=step;bounded();
  }
 }
 assert(!free_camera_motion.moving&&origin_x==oracle&&crossings==22);
 int64_t before=origin_x;tick(16);assert(origin_x==before);
 fprintf(stderr,"fast same_frame=%d endpoints=%d retargets=%d immediate=%d max_tick=%lld final=%lld\n",same_frame,crossings,retargets,jumps,(long long)max_tick,(long long)origin_x);
}
static void retarget_cases(void){
 reset(1280,800);remove("ArcanumModern/free-camera.log");start();tick(100);
 /* 15i: second crossing in reverse direction, within one viewport. */
 int64_t before=origin_x,old_end=free_camera_motion.end_x;
 pose(old_end-480,0);modern_free_camera_keep_visible(1);
 assert(origin_x==before&&free_camera_motion.moving&&free_camera_motion.end_x==old_end-736&&free_camera_motion.started==now);
 int64_t end=free_camera_motion.end_x;tick(249);assert(free_camera_motion.moving);tick(1);assert(!free_camera_motion.moving&&origin_x==end);
 FILE* log=fopen("ArcanumModern/free-camera.log","rb");assert(log);char line[1024];
 assert(fgets(line,sizeof(line),log)&&strstr(line,"event=glide_retargeted")&&strstr(line,"frames=1 duration_ms=100"));
 assert(fgets(line,sizeof(line),log)&&strstr(line,"event=glide")&&strstr(line,"duration_ms=250"));
 assert(!fgets(line,sizeof(line),log));fclose(log);
 /* A whole-viewport retarget is logged immediate, not a delayed tick. */
 reset(1280,800);remove("ArcanumModern/free-camera.log");start();old_end=free_camera_motion.end_x;
 pose(old_end+480,0);modern_free_camera_keep_visible(1);assert(!free_camera_motion.moving&&origin_x==old_end+736);
 log=fopen("ArcanumModern/free-camera.log","rb");assert(log);
 assert(fgets(line,sizeof(line),log)&&strstr(line,"event=glide_retargeted")&&strstr(line,"frames=0 duration_ms=0"));
 assert(fgets(line,sizeof(line),log)&&strstr(line,"event=jump")&&strstr(line,"frames=1 duration_ms=0"));
 assert(!fgets(line,sizeof(line),log));fclose(log);
 /* 15j: refused retarget leaves the existing trajectory/deadline. */
 reset(1280,800);start();tick(100);old_end=free_camera_motion.end_x;before=origin_x;Uint64 started=free_camera_motion.started;
 accepted_x=old_end;accepted_y=0;refuse_middle=true;
 pose(old_end+480,0);modern_free_camera_keep_visible(1);
 assert(free_camera_motion.moving&&free_camera_motion.end_x==old_end&&free_camera_motion.started==started&&origin_x==before);
 refuse_middle=false;tick(150);assert(!free_camera_motion.moving&&origin_x==old_end);
 pose(old_end+560,0);modern_free_camera_keep_visible(1);assert(free_camera_motion.moving);
 /* 15k: external pan after the tick, before crossing. */
 reset(1280,800);start();tick(100);location_origin_scroll(-500,0);before=origin_x;
 pose(before+600,0);modern_free_camera_keep_visible(1);
 assert(!free_camera_motion.moving&&free_camera_motion.held&&origin_x==before);
}
int main(int argc,char**argv){
 if(argc==2){fast_overlap(!strcmp(argv[1],"same"));return 0;}
 long_run(1280,800,22);long_run(1920,1080,14);late_frame();override();selection();edges();contexts();whole_and_middle_tile();logs();retarget_cases();
 puts("PASS: bounded free-camera glide, endpoint parity, ownership, refusal, interruption and diagnostics");
 return 0;
}
"""

animation=(root/'source/src/game/anim.c').read_text()
assert 'if (new_loc != loc) {\n                modern_free_camera_keep_visible(obj);' in animation
main=(root/'source/src/main.c').read_text()
assert 'modern_follow_camera_tick();\n        modern_free_camera_tick();\n        iso_redraw();\n        tig_window_display();' in main
menu=(root/'source/src/ui/mainmenu_ui.c').read_text()
assert 'while (mainmenu_ui_active) {\n        modern_free_camera_tick();' in menu
slides=(root/'source/src/ui/slide_ui.c').read_text()
assert 'slide_ui_active = true;\n    modern_free_camera_tick();' in slides
modern=(root/'source/src/ui/modern_ui.c').read_text()
assert 'menu_suspended=suspend;\n    if (suspend) modern_free_camera_tick();' in modern
with tempfile.TemporaryDirectory(prefix='arcanum-free-camera-') as folder:
 p=Path(folder);(p/'ArcanumModern').mkdir()
 cc=shlex.split(os.environ.get('CC','cc'))
 def build(name,main,extra=()):
  (p/f'{name}.c').write_text(harness+main)
  subprocess.run([*cc,'-std=c17','-Wall','-Wextra','-Werror',*extra,str(p/f'{name}.c'),'-lm','-o',str(p/name)],check=True)
 build('legacy',legacy_main,['-DFREE_CAMERA_ADVANCE_MS=0'])
 subprocess.run([str(p/'legacy')],cwd=p,check=True)
 assert (p/'ArcanumModern/free-camera.previous.log').stat().st_size==1024*1024
 log=(p/'ArcanumModern/free-camera.log').read_text();assert len(log.splitlines())==20 and 'frames=1 duration_ms=0' in log
 build('glide',glide_main)
 subprocess.run([str(p/'glide')],cwd=p,check=True)
 build('oracle',glide_main,['-DFREE_CAMERA_ADVANCE_MS=0'])
 assert 'pending' not in (root/'source/src/ui/modern_free_camera.inc').read_text()
 for variant in ('fast','same'):
  expected=subprocess.check_output([str(p/'oracle'),variant],cwd=p)
  actual=subprocess.check_output([str(p/'glide'),variant],cwd=p)
  assert actual==expected and len(actual.splitlines())==22
 print("PASS: retarget endpoint transcript equals real duration-zero executable; 15h allows multiple logical moves without an intervening tick")

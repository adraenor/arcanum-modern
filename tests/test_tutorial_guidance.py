"""Exercise where the tutorial sentence is drawn, when the house is sealed and the halo."""
from pathlib import Path
import shlex
import os
import subprocess,tempfile
root=Path(__file__).resolve().parents[1]
s=(root/'source/src/ui/modern_tutorial.inc').read_text(encoding='utf-8')
steps=s[s.index('enum TutorialStep {'):s.index('\n};')+3]
lessons=(root/'source/src/ui/modern_tutorial_lessons.inc').read_text(encoding='utf-8')
f=steps
for name in ('static bool tutorial_house_sealed(','static bool tutorial_click_leaves_house(',
             'static float tutorial_note_y(','static Uint8 tutorial_halo_alpha('):
 a=lessons.index(name);f+='\n'+lessons[a:lessons.index('\n}',a)+2]
# The lesson draws through these and nothing else: no second placement, and
# the sentence of a dialogue or a menu is the one the lesson last showed.
a=lessons.index('static void tutorial_draw_lesson(');body=lessons[a:lessons.index('\n}\n',a)]
assert body.count('tutorial_draw_note(')==2 and 'top=112' not in lessons
assert 'if(panel==4){tutorial_voice_stop();return;}' not in body
assert 'tutorial_draw_menu_note();' in (root/'source/src/ui/modern_ui.c').read_text(encoding='utf-8')
h=r'''
#include <stdbool.h>
#include <stdint.h>
#include <math.h>
#include <assert.h>
#include <stdio.h>
typedef uint8_t Uint8;
#define LOCATION_GET_X(l) ((l) & 0xFFFFFFFF)
#define LOCATION_GET_Y(l) (((l) >> 32) & 0xFFFFFFFF)
static int64_t at(int64_t x,int64_t y){return (400*64+x)|(786*64+y)<<32;}
'''
t=r'''
int main(void){
 /* Sealed through the lessons of the house, open for the route once the
  * options are done, open for the fight and after it. The portrait lesson
  * comes last and is taught inside. */
 assert(tutorial_house_sealed(TUTORIAL_GUIDE,false) && tutorial_house_sealed(TUTORIAL_MOVE,false));
 assert(tutorial_house_sealed(TUTORIAL_HOTBAR,true) && tutorial_house_sealed(TUTORIAL_SERVICES,false));
 assert(tutorial_house_sealed(TUTORIAL_ROUTE,false) && !tutorial_house_sealed(TUTORIAL_ROUTE,true));
 assert(!tutorial_house_sealed(TUTORIAL_FIGHT,true) && !tutorial_house_sealed(TUTORIAL_TURN,true));
 assert(!tutorial_house_sealed(TUTORIAL_DONE,true) && tutorial_house_sealed(TUTORIAL_PORTRAIT,true));

 /* The walls are the ring 17..27 by 25..35. A click inside is a walk; a
  * click on the ring or beyond it is the refusal the sentence explains. */
 assert(!tutorial_click_leaves_house(at(22,30),at(18,26)) && !tutorial_click_leaves_house(at(22,30),at(26,34)));
 assert(tutorial_click_leaves_house(at(22,30),at(17,30)) && tutorial_click_leaves_house(at(22,30),at(22,35)));
 assert(tutorial_click_leaves_house(at(18,26),at(40,30)) && tutorial_click_leaves_house(at(26,34),at(22,10)));
 /* Once outside, nothing is refused any more. */
 assert(!tutorial_click_leaves_house(at(40,30),at(60,30)) && !tutorial_click_leaves_house(at(17,30),at(10,30)));

 /* One side of the screen. In the world the sentence rests on the bottom
  * bar, at 585 of 768; it used to sit at 112, under the top bar. */
 float world=tutorial_note_y(768,50,585,0,false,5);
 assert(world==527 && world+50<=585 && world>768*.6f);
 /* Two rows grow upwards: the bottom bar stays clear. */
 assert(tutorial_note_y(768,82,585,0,false,5)+82==world+50);
 /* Over a panel, a dialogue or the map: the bottom edge. */
 float panel=tutorial_note_y(768,50,585,0,true,5);
 assert(panel==713 && panel+50<=768 && panel>world);
 /* In the inventory: above its quick slots, whatever the height. */
 assert(tutorial_note_y(768,50,585,706,true,5)==648 && tutorial_note_y(768,82,585,706,true,5)+82==698);
 /* A dock lower than the screen never pushes the sentence off it. */
 assert(tutorial_note_y(768,50,585,900,true,5)+50<=768);
 /* In the options, flush with the edge, under the last row of buttons. */
 assert(tutorial_note_y(768,50,585,0,true,0)==718);

 /* A solid edge, then a glow that only fades, and never quite goes out
  * while it pulses. */
 for(int ring=0;ring<3;ring++)assert(tutorial_halo_alpha(ring,0)==255 && tutorial_halo_alpha(ring,1)==255);
 for(int ring=3;ring<11;ring++){
  assert(tutorial_halo_alpha(ring,1)>tutorial_halo_alpha(ring+1,1));
  assert(tutorial_halo_alpha(ring,1)>tutorial_halo_alpha(ring,0) && tutorial_halo_alpha(ring,0)>0);
 }
 assert(tutorial_halo_alpha(3,1)==190 && tutorial_halo_alpha(3,0)>=100);
 puts("Sealed house, refused click, one place for the sentence and halo: OK");
}
'''
with tempfile.TemporaryDirectory() as tmp:
 p=Path(tmp);(p/'test.c').write_text(h+f+t,encoding='utf-8')
 subprocess.run([*shlex.split(os.environ.get('CC','cc')),'-std=c11',str(p/'test.c'),'-o',str(p/'test'),'-lm'],check=True)
 subprocess.run([str(p/'test')],check=True)

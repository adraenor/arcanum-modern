"""Module scripts and dialogue cannot reach outside the engine's tables."""
import os
from pathlib import Path
import re
import shlex
import subprocess
import tempfile

game = Path(__file__).resolve().parents[1] / 'source/src/game'
script, quest, rumor, area, header = (
    (game / name).read_text(encoding='utf-8')
    for name in ('script.c', 'quest.c', 'rumor.c', 'area.c', 'script.h'))


def function(source, signature):
    start = source.index('\n' + signature) + 1
    return source[start:source.index('\n}', start) + 2] + '\n'


def optional(source, signature):
    return function(source, signature) if '\n' + signature in source else ''


def block(source, start, end):
    first = source.index(start)
    return source[first:source.index(end, first) + len(end)] + '\n'


defines = ''.join(re.findall(r'^#define (?:MAX_|LOCAL_).*\n', script, re.M))
actions = ''.join(
    script[script.index('    case ' + name + ':'):script.index('    case ' + following + ':')]
    for name, following in (('SAT_SET_LOCAL_FLAG', 'SAT_ASSIGN_NUM'),
                            ('SAT_DAMAGE', 'SAT_CAST_SPELL_ON'),
                            ('SAT_CHANGE_SCRIPT', 'SAT_SET_GLOBAL_FLAG')))
condition = script[script.index('    case SCT_LOCAL_FLAG:'):script.index('    case SCT_EQ:')]

code = r'''
#include <assert.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#define SDL_arraysize(a) (sizeof(a)/sizeof((a)[0]))
#define CALLOC calloc
#define MALLOC malloc
#define FREE free
#define OBJ_HANDLE_NULL 0
#define TIG_MAX_PATH 260
#define MAX_RUMORS 2000
#define NEXT -1
#define tig_debug_printf(...) ((void)0)
enum { OBJ_F_TYPE, OBJ_F_PC_GLOBAL_VARIABLES, OBJ_F_PC_GLOBAL_FLAGS, OBJ_F_SCRIPTS_IDX,
       OBJ_F_PC_QUEST_IDX, OBJ_F_PC_RUMOR_IDX };
enum { OBJ_TYPE_PC=15, OBJ_TYPE_NPC, CDF_IGNORE_RESISTANCE=1 };
enum { SAT_SET_LOCAL_FLAG, SAT_CLEAR_LOCAL_FLAG, SAT_DAMAGE, SAT_CHANGE_SCRIPT, SCT_LOCAL_FLAG };
''' + defines + block(header, 'typedef enum ScriptAttachmentPoint', '} ScriptAttachmentPoint;') \
    + block(header, 'typedef enum ScriptFocusObject', '} ScriptFocusObject;') \
    + block(header, 'typedef enum ScriptValueType', '} ScriptValueType;') + r'''
typedef unsigned int ScriptFlags;
typedef struct { unsigned int flags,counters; } ScriptHeader;
typedef struct { ScriptHeader hdr; int num; } Script;
typedef struct { int type; uint8_t op_type[8]; int op_value[8]; } ScriptAction;
''' + block(header, 'typedef struct ScriptCondition {', '} ScriptCondition;') \
    + block(header, 'typedef struct ScriptFile {', '} ScriptFile;') + r'''
typedef struct Node { int64_t obj; struct Node* next; } ObjectNode;
typedef struct { ObjectNode* head; int num_sectors; } ObjectList;
typedef struct { Script* script; int64_t triggerer_obj,attachee_obj,extra_obj; int attachment_point; } ScriptInvocation;
''' + block(script, 'typedef struct ScriptState {', '} ScriptState;') + r'''
static int logs;
static char last_log[128];
void gamelib_save_log(const char* event,const char* detail)
{
    assert(!strcmp(event,"script_number_ignored"));
    snprintf(last_log,sizeof(last_log),"%s",detail);
    logs++;
}

/* Every table sits between guard words, so a wrong access shows up without a sanitizer. */
#define GUARD 5000
#define GUARD_VALUE 0x5A5A5A5A
static int vars_store[MAX_GLOBAL_VARS+2*GUARD],flags_store[MAX_GLOBAL_FLAGS+2*GUARD],quest_store[1000+2*GUARD];
static uint8_t rumor_store[8000],area_store[1000];
static int *script_global_vars=vars_store+GUARD,*script_global_flags=flags_store+GUARD,*quest_gstate=quest_store+GUARD;
static uint8_t *rumor_qstate=rumor_store+4000,*area_flags=area_store+500;
static int num_areas=82,area_last_known_area;
static void fill(int* store,int count)
{
    for(int i=0;i<count+2*GUARD;i++)store[i]=i<GUARD||i>=count+GUARD?GUARD_VALUE:0;
}
static void guarded(const int* store,int count)
{
    for(int i=0;i<GUARD;i++)assert(store[i]==GUARD_VALUE&&store[GUARD+count+i]==GUARD_VALUE);
}

static int64_t pc=1;
static int array_low,array_high;
static void touched(int index){if(index<array_low)array_low=index;if(index>array_high)array_high=index;}
static int obj_field_int32_get(int64_t obj,int field){assert(obj&&field==OBJ_F_TYPE);return obj==pc?OBJ_TYPE_PC:OBJ_TYPE_NPC;}
static unsigned pc_values[2][0x10000];
static unsigned obj_arrayfield_uint32_get(int64_t obj,int field,int index){(void)obj;touched(index);return index<0||index>0xFFFF?1:pc_values[field-1][index];}
static void obj_arrayfield_uint32_set(int64_t obj,int field,int index,unsigned value){(void)obj;touched(index);if(index>=0&&index<=0xFFFF)pc_values[field-1][index]=value;}
static int64_t rumor_times[MAX_RUMORS];
static int64_t obj_arrayfield_int64_get(int64_t obj,int field,int index){(void)obj;(void)field;touched(index);return index<0||index>=MAX_RUMORS?1:rumor_times[index];}
static void obj_arrayfield_int64_set(int64_t obj,int field,int index,int64_t value){(void)obj;(void)field;touched(index);if(index>=0&&index<MAX_RUMORS)rumor_times[index]=value;}
static Script scripts[36];
static void obj_arrayfield_script_get(int64_t obj,int field,int index,Script* scr){(void)obj;(void)field;touched(index);*scr=scripts[(unsigned)index<36?index:0];}
static void obj_arrayfield_script_set(int64_t obj,int field,int index,Script* scr){(void)obj;(void)field;touched(index);if((unsigned)index<36)scripts[index]=*scr;}
static int64_t player_get_local_pc_obj(void){return pc;}
typedef struct { int64_t value; } DateTime;
static DateTime sub_45A7C0(void){return (DateTime){77};}
enum { UI_PRIMARY_BUTTON_WORLDMAP };
#define ui_toggle_primary_button(a,b) ((void)0)
#define script_list_vicinity(a,b,c) abort()
#define OBJ_TM_PC 0
#define OBJ_TM_NPC 0
#define OBJ_TM_SCENERY 0
#define OBJ_TM_CONTAINER 0
#define OBJ_TM_PORTAL 0
static ObjectNode crowd[120];
static void object_list_followers(int64_t obj,ObjectList* l){(void)obj;l->head=crowd;l->num_sectors=0;}
#define object_list_party(a,b) abort()
#define object_list_team(a,b) abort()
static void sub_44B8F0(ScriptFocusObject type,ObjectList* l){(void)type;(void)l;}
typedef struct { int before[8]; int dam[5]; int after[8]; unsigned dam_flags; } CombatContext;
#define DAMAGE_TYPE_COUNT 5
static int hits,hit_type;
static void sub_4B2210(int64_t a,int64_t b,CombatContext* c){(void)a;(void)b;memset(c,0,sizeof(*c));}
static void combat_dmg(CombatContext* c){hits++;for(int i=0;i<8;i++)assert(!c->before[i]&&!c->after[i]);for(int i=0;i<5;i++)if(c->dam[i])hit_type=i;}

/* Script files in memory. */
typedef struct { uint8_t data[64+132*8]; int size,at; } TigFile;
static TigFile file;
static int streams;
static int tig_file_fread(void* out,size_t size,size_t count,TigFile* f)
{
    size_t whole=(size_t)(f->size-f->at)/size;
    if(whole>count)whole=count;
    memcpy(out,f->data+f->at,whole*size);
    f->at+=(int)(whole*size);
    return (int)whole;
}
static int tig_file_fseek(TigFile* f,int offset,int origin){assert(origin==SEEK_CUR);f->at+=offset;return 0;}
static int tig_file_ftell(TigFile* f){return f->at;}
static int tig_file_filelength(TigFile* f){return f->size;}
static TigFile* tig_file_fopen(const char* path,const char* mode){(void)path;(void)mode;file.at=0;streams++;return &file;}
static void tig_file_fclose(TigFile* f){(void)f;streams--;}
static bool script_name_build_scr_name(int id,char* path,size_t size){(void)id;path[0]='\0';return size!=0;}
static void campaign_repair_script(int id,ScriptFile* f){(void)id;(void)f;}
typedef struct { int script_id; DateTime datetime; int ref_count; ScriptFile* file; } ScriptCacheEntry;
static ScriptCacheEntry script_cache_entries[2];
''' + optional(script, 'bool script_index_valid(')

code += ''.join(function(script, signature) for signature in (
    'int script_global_var_get(', 'void script_global_var_set(', 'int script_global_flag_get(',
    'void script_global_flag_set(', 'int script_pc_var_get(', 'void script_pc_var_set(',
    'int script_pc_flag_get(', 'void script_pc_flag_set(', 'bool script_local_flag_get(',
    'void script_local_flag_set(', 'int script_local_counter_get(',
    'void script_local_counter_set(', 'int script_resolve_focus_obj(', 'int64_t script_get_obj(',
    'void script_set_obj(', 'int script_get_value(', 'void script_set_value(',
    'bool script_file_create(', 'bool script_file_destroy(', 'bool script_file_load_hdr(',
    'bool script_file_load_code(', 'bool cache_add('))
code += '#define quest_num_to_idx(num) ((num) - 1000)\n#define MAX_QUEST 1000\n'
code += '''enum { QUEST_STATE_UNKNOWN,QUEST_STATE_MENTIONED,QUEST_STATE_ACCEPTED,QUEST_STATE_ACHIEVED,QUEST_STATE_COMPLETED,QUEST_STATE_OTHER_COMPLETED,QUEST_STATE_BOTCHED,QUEST_STATE_COUNT };
#define QUEST_BOTCHED_MODIFIER 0x100
typedef struct { DateTime datetime; int state; } PcQuestState;
static PcQuestState quest_states[1000];
static void obj_arrayfield_pc_quest_get(int64_t obj,int field,int index,PcQuestState* out){(void)obj;(void)field;touched(index);*out=quest_states[index<1000||index>1999?0:index-1000];}
'''
code += function(quest, 'int quest_global_state_get(') + function(quest, 'int quest_global_state_set(')
code += function(quest, 'int quest_state_get(')
code += '#define rumor_num_to_idx(num) ((num) - 1000)\n'
code += function(rumor, 'bool rumor_qstate_get(') + function(rumor, 'void rumor_qstate_set(')
code += function(rumor, 'void rumor_set_known_internal(') + function(rumor, 'bool rumor_known_get(')
code += function(rumor, 'void rumor_known_set(')
code += '#define AREA_KNOWN 1u\n'
code += function(area, 'bool area_is_known(') + function(area, 'bool area_set_known(')
code += r'''
static int taken;
static int script_execute_action(ScriptAction* action,int line,ScriptState* state)
{
    ObjectList objects;
    int64_t handles[100];
    CombatContext combat;
    (void)line;
    switch(action->type){
''' + actions + r'''
    default: taken=action->op_value[0]; return NEXT;
    }
}
static int check(ScriptCondition* condition,int line,ScriptState* state)
{
    int rc=0,value;
    switch(condition->type){
''' + condition + r'''
    }
    return rc;
}
static void make(int num,int max,int present)
{
    memset(&file,0,sizeof(file));
    memcpy(file.data+52,&num,4);
    memcpy(file.data+56,&max,4);
    for(int i=0;i<present;i++)memcpy(file.data+64+132*i,&(int){i+1},4);
    file.size=64+132*present;
}
static const int outside[]={-1,-33,-2000,3737,2000,10,1<<20,INT32_MAX,INT32_MIN};

int main(int argc,char** argv)
{
    const char* mode=argc>1?argv[1]:"";
    Script running={{0,0},1};
    ScriptInvocation invocation={&running,2,3,4,SAP_USE};
    ScriptState state={.invocation=&invocation};

    if(!strcmp(mode,"file")){
        make(3,3,3);
        assert(cache_add(0,9)&&script_cache_entries[0].file->num_entries==3);
        for(int i=0;i<3;i++)assert(script_cache_entries[0].file->entries[i].type==i+1);
        script_file_destroy(script_cache_entries[0].file);
        /* A wrong capacity does not matter: the entries decide the size. */
        make(8,1,8);
        assert(cache_add(0,9)&&script_cache_entries[0].file->entries[7].type==8);
        script_file_destroy(script_cache_entries[0].file);
        make(0,0,0);
        assert(cache_add(0,9)&&!script_cache_entries[0].file->num_entries);
        script_file_destroy(script_cache_entries[0].file);
        script_cache_entries[1].script_id=0;
        make(-1,1,1);assert(!cache_add(1,9));
        make(3,3,2);assert(!cache_add(1,9));
        make(INT32_MAX,INT32_MAX,2);assert(!cache_add(1,9));
        file.size=60;assert(!cache_add(1,9));
        file.size=4;assert(!cache_add(1,9));
        assert(!script_cache_entries[1].script_id&&!streams);
        puts("PASS: script files load by their real size and bad ones are refused without leaks");
        return 0;
    }
    if(!strcmp(mode,"global")){
        fill(vars_store,MAX_GLOBAL_VARS);fill(flags_store,MAX_GLOBAL_FLAGS);
        for(int i=0;i<MAX_GLOBAL_VARS;i++){script_set_value(SVT_GL_VAR,i,&state,i*3-1);assert(script_get_value(SVT_GL_VAR,i,&state)==i*3-1);}
        for(int i=0;i<3200;i++){script_set_value(SVT_GL_FLAG,i,&state,1);assert(script_get_value(SVT_GL_FLAG,i,&state)==1);script_global_flag_set(i,i%3==0);}
        for(int i=0;i<3200;i++)assert(script_global_flag_get(i)==(i%3==0));
        assert(!logs);
        for(size_t i=0;i<SDL_arraysize(outside);i++){
            int v=outside[i];
            if(v<0||v>=MAX_GLOBAL_VARS){script_set_value(SVT_GL_VAR,v,&state,42);assert(!script_get_value(SVT_GL_VAR,v,&state));}
            if(v<0||v>=3200){script_set_value(SVT_GL_FLAG,v,&state,1);assert(!script_get_value(SVT_GL_FLAG,v,&state));}
        }
        guarded(vars_store,MAX_GLOBAL_VARS);guarded(flags_store,MAX_GLOBAL_FLAGS);
        for(int i=0;i<MAX_GLOBAL_VARS;i++)assert(script_global_var_get(i)==i*3-1);
        assert(logs==2&&!strcmp(last_log,"global flag -1"));
        puts("PASS: global variables and flags stay inside their tables; one log line for each");
        return 0;
    }
    if(!strcmp(mode,"local")){
        state.field_3C4=state.field_398=GUARD_VALUE;
        for(int i=0;i<10;i++){script_set_value(SVT_LC_VAR,i,&state,i+7);script_set_obj(SFO_LOCAL_OBJECT,i,&state,i+90);}
        for(size_t i=0;i<SDL_arraysize(outside);i++){
            script_set_value(SVT_LC_VAR,outside[i],&state,42);
            script_set_obj(SFO_LOCAL_OBJECT,outside[i],&state,42);
            assert(!script_get_value(SVT_LC_VAR,outside[i],&state));
            assert(script_get_obj(SFO_LOCAL_OBJECT,outside[i],&state)==OBJ_HANDLE_NULL);
        }
        assert(state.field_3C4==GUARD_VALUE&&state.field_398==GUARD_VALUE);
        for(int i=0;i<10;i++)assert(script_get_value(SVT_LC_VAR,i,&state)==i+7&&script_get_obj(SFO_LOCAL_OBJECT,i,&state)==i+90);
        assert(logs==2);
        for(int i=0;i<119;i++){crowd[i].obj=i+1000;crowd[i].next=&crowd[i+1];}
        struct { int64_t objs[100],guard; } all={.guard=GUARD_VALUE};
        ObjectList list;
        assert(script_resolve_focus_obj(SFO_EVERYONE_IN_GROUP,0,&state,all.objs,&list)==100&&all.guard==GUARD_VALUE);
        crowd[4].next=NULL;
        assert(script_resolve_focus_obj(SFO_EVERYONE_IN_GROUP,0,&state,all.objs,&list)==6&&all.objs[5]==2);
        puts("PASS: local variables, local objects and full groups stay inside the running script");
        return 0;
    }
    if(!strcmp(mode,"wrap")){
        /* Raven's dialogue tests and sets "lc4", Killian Drake's sets "lf241". */
        scripts[SAP_DIALOG]=(Script){{0,0x04030201},5};
        assert(script_local_counter_get(1,SAP_DIALOG,4)==1&&script_local_counter_get(1,SAP_DIALOG,21)==2);
        script_local_counter_set(1,SAP_DIALOG,4,3);
        assert(scripts[SAP_DIALOG].hdr.counters==0x04030203);
        script_local_flag_set(1,SAP_DIALOG,241,true);
        assert(scripts[SAP_DIALOG].hdr.flags==1u<<17&&script_local_flag_get(1,SAP_DIALOG,17));
        script_local_flag_set(1,SAP_DIALOG,31,true);script_local_flag_set(1,SAP_DIALOG,241,false);
        assert(scripts[SAP_DIALOG].hdr.flags==1u<<31&&script_local_flag_get(1,SAP_DIALOG,-1));
        ScriptAction set={SAT_SET_LOCAL_FLAG,{SVT_NUMBER},{33}};
        script_execute_action(&set,0,&state);assert(running.hdr.flags==2);
        ScriptCondition test={.type=SCT_LOCAL_FLAG,.op_type={SVT_NUMBER},.op_value={33},.action={99,{0},{1}},.els={99,{0},{2}}};
        check(&test,0,&state);assert(taken==1);
        set.type=SAT_CLEAR_LOCAL_FLAG;script_execute_action(&set,0,&state);assert(!running.hdr.flags);
        check(&test,0,&state);assert(taken==2);
        for(int i=0;i<4;i++)script_set_value(SVT_COUNTER,i,&state,200+i);
        assert(running.hdr.counters==0xCBCAC9C8u&&script_get_value(SVT_COUNTER,4,&state)==200);
        assert(!logs);
        puts("PASS: local flags and counters keep wrapping around as shipped dialogue expects");
        return 0;
    }
    if(!strcmp(mode,"player")){
        script_set_value(SVT_PC_VAR,SFO_PLAYER<<16|0xFFFF,&state,8);assert(script_pc_var_get(pc,0xFFFF)==8);
        script_pc_flag_set(pc,65535,1);assert(script_pc_flag_get(pc,65535)==1);
        for(size_t i=0;i<SDL_arraysize(outside);i++){
            int v=outside[i];if(v>=0&&v<0x10000)continue;
            script_pc_var_set(pc,v,1);script_pc_flag_set(pc,v,1);
            assert(!script_pc_var_get(pc,v)&&!script_pc_flag_get(pc,v));
        }
        for(int i=1000;i<1000+MAX_RUMORS;i+=7){assert(!rumor_known_get(pc,i));rumor_known_set(pc,i);assert(rumor_known_get(pc,i));}
        int bad[]={0,-1143,999,3000,4180,INT32_MAX,INT32_MIN};
        for(int i=0;i<7;i++){rumor_known_set(pc,bad[i]);assert(!rumor_known_get(pc,bad[i]));}
        ScriptAction change={SAT_CHANGE_SCRIPT,{SFO_PLAYER,SVT_NUMBER,SVT_NUMBER},{0,SAP_CRITICAL_MISS,55}};
        script_execute_action(&change,0,&state);assert(scripts[35].num==55);
        change.op_value[1]=36;script_execute_action(&change,0,&state);
        change.op_value[1]=-1;script_execute_action(&change,0,&state);
        assert(array_low>=0&&array_high<=0xFFFF);
        puts("PASS: player variables, flags, rumors and script slots never get a wrong index");
        return 0;
    }
    if(!strcmp(mode,"world")){
        fill(quest_store,1000);memset(rumor_store,0x5A,sizeof(rumor_store));memset(rumor_qstate,0,MAX_RUMORS/8+1);
        memset(area_store,0x5A,sizeof(area_store));memset(area_flags,0,num_areas);
        assert(quest_global_state_set(1000,QUEST_STATE_COMPLETED)==QUEST_STATE_COMPLETED);
        assert(quest_global_state_set(1999,QUEST_STATE_BOTCHED)==QUEST_STATE_BOTCHED&&quest_global_state_get(1999)==QUEST_STATE_BOTCHED);
        int quests[]={2,999,2000,-1,INT32_MIN,INT32_MAX};
        for(int i=0;i<6;i++){quest_global_state_set(quests[i],QUEST_STATE_COMPLETED);assert(!quest_global_state_get(quests[i]));}
        guarded(quest_store,1000);
        quest_states[0].state=QUEST_STATE_ACHIEVED;quest_states[999].state=QUEST_STATE_ACCEPTED|QUEST_BOTCHED_MODIFIER;
        assert(quest_state_get(pc,1000)==QUEST_STATE_ACHIEVED&&quest_state_get(pc,1999)==QUEST_STATE_BOTCHED);
        for(int i=0;i<6;i++)assert(quest_state_get(pc,quests[i])==QUEST_STATE_UNKNOWN&&!quest_state_get(7,quests[i]));
        rumor_qstate_set(2999);assert(rumor_qstate_get(2999)&&!rumor_qstate_get(2998));
        int rumors[]={0,999,3000,-1143,INT32_MIN,INT32_MAX};
        for(int i=0;i<6;i++){rumor_qstate_set(rumors[i]);assert(!rumor_qstate_get(rumors[i]));}
        for(int i=0;i<4000;i++)assert(rumor_store[i]==0x5A);
        assert(area_set_known(pc,81)&&area_is_known(pc,81)&&area_last_known_area==81);
        int areas[]={-1,82,400,INT32_MIN,INT32_MAX};
        for(int i=0;i<5;i++)assert(!area_set_known(pc,areas[i])&&!area_is_known(pc,areas[i]));
        assert(area_last_known_area==81);
        for(int i=0;i<500;i++)assert(area_store[i]==0x5A&&(i<num_areas||area_flags[i]==0x5A));
        assert(logs==3);
        ScriptAction damage={SAT_DAMAGE,{SFO_TRIGGERER,SVT_NUMBER,SVT_NUMBER},{0,12,4}};
        script_execute_action(&damage,0,&state);assert(hits==1&&hit_type==4);
        damage.op_value[2]=5;script_execute_action(&damage,0,&state);
        damage.op_value[2]=-1;script_execute_action(&damage,0,&state);
        assert(hits==1);
        puts("PASS: quests, rumors, areas and damage types stay inside their tables");
        return 0;
    }
    return 2;
}
'''
with tempfile.TemporaryDirectory(prefix='renaissance-script-limits-') as temporary:
    source = Path(temporary) / 'test.c'
    binary = Path(temporary) / 'test'
    source.write_text(code, encoding='utf-8')
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-std=c17', '-Wall', '-Wextra', '-Werror',
                    '-Wno-unused-function', '-Wno-unused-parameter', '-UNDEBUG',
                    str(source), '-o', str(binary)], check=True)
    modes = ('file', 'global', 'local', 'wrap', 'player', 'world')
    results = {mode: subprocess.run([str(binary), mode]).returncode for mode in modes}
    assert not any(results.values()), results

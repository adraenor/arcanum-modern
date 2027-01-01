#!/usr/bin/env python3
"""Check which file an optional NPC portrait is read from, and when there is none."""
from pathlib import Path
import os, shlex, subprocess, tempfile

ROOT = Path(__file__).resolve().parents[1]
source = (ROOT / 'source/src/ui/modern_npc_portrait.c').read_text()
source = '\n'.join(line for line in source.splitlines() if not line.startswith('#include "') and 'SDL3' not in line)
header = (ROOT / 'source/src/ui/modern_npc_portrait.h').read_text()
code = r'''
#define _GNU_SOURCE
#include <assert.h>
#include <ctype.h>
#include <limits.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
''' + header + r'''
enum {OBJ_HANDLE_NULL, OBJ_F_TYPE=1, OBJ_F_SPELL_FLAGS, OBJ_F_DESCRIPTION, OBJ_TYPE_PC, OBJ_TYPE_NPC, OSF_POLYMORPHED=8};
typedef enum {SDL_PATHTYPE_NONE, SDL_PATHTYPE_FILE, SDL_PATHTYPE_DIRECTORY} SDL_PathType;
typedef struct {SDL_PathType type;} SDL_PathInfo;
#define SDL_snprintf snprintf
static char* SDL_strlwr(char* s){for(char* c=s;*c;c++)*c=(char)tolower((unsigned char)*c);return s;}
static bool SDL_GetPathInfo(const char* p,SDL_PathInfo* i){
    struct stat s;if(stat(p,&s))return false;
    i->type=S_ISDIR(s.st_mode)?SDL_PATHTYPE_DIRECTORY:SDL_PATHTYPE_FILE;return true;
}
static bool media=true;static const char* module="Arcanum";
static int type=OBJ_TYPE_NPC,flags,description=30616;
static bool modern_media_enabled(void){return media;}
static const char* gamelib_loaded_module_name_get(void){return module;}
static int obj_field_int32_get(int64_t o,int f){(void)o;return f==OBJ_F_TYPE?type:f==OBJ_F_SPELL_FLAGS?flags:description;}
''' + source + r'''
static void touch(const char* p){FILE* f=fopen(p,"wb");assert(f);fclose(f);}
int main(void){
    char path[512];
    assert(!modern_npc_portraits_installed() && !modern_npc_portrait_get(1));
    mkdir("modern-ui",0700);mkdir("modern-ui/hd-npc-portraits",0700);
    assert(modern_npc_portraits_installed() && !modern_npc_portrait_get(1));
    touch("modern-ui/hd-npc-portraits/arcanum-30616.png");
    int number=modern_npc_portrait_get(1);
    assert(number==MODERN_NPC_PORTRAIT_FIRST+30616 && modern_npc_portrait_path(number,path,sizeof(path)));
    assert(!strcmp(path,"modern-ui/hd-npc-portraits/arcanum-30616.png"));
    assert(!modern_npc_portrait_path(1012,path,sizeof(path)) && !modern_npc_portrait_path(number,path,8));
    assert(!modern_npc_portrait_get(OBJ_HANDLE_NULL));
    module="Vormantown";assert(!modern_npc_portrait_get(1));module="Arcanum";
    type=OBJ_TYPE_PC;assert(!modern_npc_portrait_get(1));type=OBJ_TYPE_NPC;
    flags=OSF_POLYMORPHED;assert(!modern_npc_portrait_get(1));flags=0;
    media=false;assert(!modern_npc_portrait_get(1) && !modern_npc_portraits_installed());media=true;
    int refused[]={0,-1,INT_MIN,INT_MAX,30617};
    for(int i=0;i<5;i++){description=refused[i];assert(!modern_npc_portrait_get(1));}
    mkdir("modern-ui/hd-npc-portraits/arcanum-30617.png",0700);assert(!modern_npc_portrait_get(1));
    puts("PASS: NPC portraits follow the module, the replacement media setting and polymorph, and refuse unusable numbers");
}
'''
with tempfile.TemporaryDirectory(prefix='arcanum-npc-portrait-') as folder:
    work = Path(folder)
    (work / 'test.c').write_text(code)
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-std=c17', '-Wall', '-Wextra', '-Werror',
                    str(work / 'test.c'), '-o', str(work / 'test')], check=True)
    subprocess.run([str(work / 'test')], cwd=work, check=True)

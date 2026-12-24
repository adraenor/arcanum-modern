"""Exercise campaign repairs with synthetic data, without distributing game files."""
import hashlib
import os
from pathlib import Path
import re
import shlex
import struct
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
game = root / 'source/src/game'
script = (game / 'script.c').read_text()
types = (game / 'script.h').read_text()
dialog = (game / 'dialog.c').read_text()


def function(source, name):
    return re.search(rf'(?ms)^(?:static )?(?:void|bool|int|DialogFileEntry\*) {name}\([^;]*?\n\{{\n.*?^\}}', source)[0]


assert 'script_repair_campaign_code(script_id, script_cache_entries[cache_entry_id].file);' in script
assert 'dialog_prepare_warden(stream, dialog->path);' in dialog
assert 'dialog_repair_campaign_routes(&dialog);' in dialog

# Substitute only the fingerprints in the test translation unit. Keep the
# production matching code, table indices, sizes and real SHA-256 implementation.
repair = function(script, 'script_repair_campaign_code')
checks = []
for number, count, index, offset, old, new in (
    (1537, 14, 3, 56, 30, 6), (1539, 19, 3, 56, 35, 6),
    (1164, 3, 0, 56, 2685, 2688), (2922, 20, 14, 12, 2642, 2462),
    (2928, 19, 8, 56, 46, -2928),
):
    data = bytearray(count * 132)
    struct.pack_into('<i', data, index * 132 + offset, old)
    digest = re.search(rf'\{{ {number}, [^"]+"([0-9a-f]{{64}})"', repair)[1]
    repair = repair.replace(digest, hashlib.sha256(data).hexdigest())
    checks.append(f'check_script({number}, {count}, {index * 132 + offset}, {old}, {new});')

code = r'''
#define _POSIX_C_SOURCE 200809L
#include <assert.h>
#include <stdlib.h>
#include <stdio.h>
#include <strings.h>
#include "modern_campaign_resource.h"
#define SDL_strcasecmp strcasecmp
#define STRDUP strdup
#define FREE free
#define TIG_MAX_PATH 260
typedef int ScriptFlags, DateTime, TigTextEncoding;
static const char* module = "Arcanum";
static const char* gamelib_current_module_name_get(void) { return module; }
typedef struct { int field_17EC, pc_obj; } DialogState;
enum { GENDER_FEMALE, GENDER_MALE, STAT_BEAUTY, STAT_STRENGTH };
#define dialog_speaker_get(pc) (pc)
static int beauty, speaker_strength, flag4;
static int stat_level_get(int pc, int stat) {
    assert(pc==42 && (stat==STAT_BEAUTY || stat==STAT_STRENGTH));
    return stat==STAT_BEAUTY ? beauty : speaker_strength;
}
static bool sub_4150D0(DialogState* state, char* conditions) {
    assert(state->pc_obj==42);
    if (!strcmp(conditions,"lf4 1")) return flag4;
    if (!strcmp(conditions,"lf4 0")) return !flag4;
    return !strcmp(conditions,"re 60, ch 10") || !strcmp(conditions,"re 60, ch 10, lf8 0");
}
''' + types[types.index('typedef struct ScriptAction'):types.index('typedef struct ScriptHeader')] + repair + '\n' + (
    dialog[dialog.index('typedef struct DialogFileEntry'):dialog.index('static void dialog_state_init')]
) + '\n'.join(function(dialog, name) for name in (
    'dialog_entry_compare', 'dialog_campaign_entry', 'dialog_campaign_line',
    'dialog_thorvald_legacy_threat', 'dialog_repair_campaign_routes',
    'dialog_reply_available', 'dialog_repair_warden'
)) + r'''

static void check_script(int id, int count, size_t offset, int old, int replacement)
{
    ScriptCondition entries[20] = {0}, expected[20] = {0};
    ScriptFile file = { .num_entries=count, .entries=entries };
    memcpy((char*)entries + offset, &old, sizeof(old));
    memcpy(expected, entries, sizeof(entries));
    module = "Vormantown";
    script_repair_campaign_code(id, &file);
    assert(!memcmp(entries, expected, sizeof(entries)));
    module = "Arcanum";
    entries[0].type = 1;
    script_repair_campaign_code(id, &file);
    entries[0].type = 0;
    assert(!memcmp(entries, expected, sizeof(entries)));
    script_repair_campaign_code(id, &file);
    script_repair_campaign_code(id, &file);
    memcpy((char*)expected + offset, &replacement, sizeof(replacement));
    assert(!memcmp(entries, expected, sizeof(entries)));
}

static DialogFileEntry reply(int num, int iq, char* condition, int target, char* action)
{
    return (DialogFileEntry){ .num=num, .iq=iq, .data.gender=-1,
        .conditions=condition, .response_val=target, .actions=action };
}

static void check_thorvald(void)
{
    char* effects="gf1035 1, gf2526 1, ru2027, gf2701 1";
    DialogFileEntry rows[] = {
        reply(123,5,"gf1040 1,gf1035 0",142,NULL),
        { .num=152, .actions=effects },
        reply(320,5,"gf1035 0,gf1040 1",325,NULL),
        { .num=325, .actions=effects },
        { .num=526 },
        reply(533,5,strdup("gf1040 0,gf1040 1"),152,NULL),
    };
    DialogFile dlg = { .path="dlg\\01066ThorvaldDialogue.dlg", .entries=rows, .entries_length=6 };
    rows[1].actions = "custom";
    dialog_repair_campaign_routes(&dlg);
    assert(!strcmp(rows[5].conditions,"gf1040 0,gf1040 1"));
    rows[1].actions = effects;
    dialog_repair_campaign_routes(&dlg);
    dialog_repair_campaign_routes(&dlg);
    assert(!strcmp(rows[5].conditions,"gf1035 0,gf1040 1"));
    assert(rows[5].conditions != rows[2].conditions && rows[5].response_val == 152);
    assert(!rows[5].actions && rows[1].actions == effects);
    free(rows[5].conditions);
}

static void check_spectacles(bool hotfix)
{
    DialogFileEntry rows[] = {
        { .num=235, .actions="in-2806" },
        reply(672,-4,NULL,675,hotfix ? "re -5" : "lf4 , re -5"),
        reply(674,-4,NULL,0,"in-2806, qu1042 2"),
        { .num=675 },
        reply(676,-4,hotfix ? "lf4 1" : "st -14",0,"co, fl 522"),
        reply(677,-4,hotfix ? "lf4 0" : "st 15",681,NULL),
        { .num=681 }, reply(682,-4,NULL,0,NULL),
    };
    DialogFile dlg = { .path="dlg\\01066ThorvaldDialogue.dlg", .entries=rows, .entries_length=8 };
    DialogState state = { .field_17EC=675, .pc_obj=42 };
    rows[7].actions="custom";
    dialog_repair_campaign_routes(&dlg);
    assert(!rows[6].actions);
    rows[7].actions=NULL;
    rows[6].actions="custom";
    dialog_repair_campaign_routes(&dlg);
    assert(!strcmp(rows[6].actions,"custom"));
    rows[6].actions=NULL;
    dialog_repair_campaign_routes(&dlg);
    char* action=rows[6].actions;
    assert(action && action!=rows[0].actions && !strcmp(action,"in-2806"));
    dialog_repair_campaign_routes(&dlg);
    assert(rows[6].actions==action && !rows[5].actions && !rows[7].actions);
    assert(!strcmp(rows[2].actions,"in-2806, qu1042 2"));
    assert(!strcmp(rows[4].actions,"co, fl 522"));
    for (speaker_strength=14; speaker_strength<=15; speaker_strength++) {
        for (flag4=0; flag4<=1; flag4++) {
            bool success=hotfix ? !flag4 : speaker_strength>=15;
            assert(dialog_reply_available(&state,&dlg,&rows[4])==!success);
            assert(dialog_reply_available(&state,&dlg,&rows[5])==success);
        }
    }
    free(action);
}

static void check_myrth(void)
{
    char* effects="mm17,mm 6,qu1018 4,ss 9";
    DialogFileEntry rows[] = {
        { .num=267 }, reply(270,5,"re 60, be 14, ch 10",279,NULL), { .num=279, .actions=effects },
    };
    DialogFile dlg = { .path="dlg\\01076MyrthDialogue.dlg", .entries=rows, .entries_length=3 };
    DialogState state = { .field_17EC=267, .pc_obj=42 };
    rows[1].data.gender=GENDER_FEMALE;
    beauty=13;
    assert(!dialog_reply_available(&state,&dlg,&rows[1]));
    beauty=14;
    assert(dialog_reply_available(&state,&dlg,&rows[1]));
    module="Vormantown";
    assert(!dialog_reply_available(&state,&dlg,&rows[1]));
    module="Arcanum";
    rows[1].data.gender=GENDER_MALE;
    assert(!dialog_reply_available(&state,&dlg,&rows[1]));
    rows[1].data.gender=GENDER_FEMALE;
    rows[2].actions="custom";
    assert(!dialog_reply_available(&state,&dlg,&rows[1]));
    rows[2].actions=effects;
    rows[1].conditions="re 60, ch 10, lf8 0";
    beauty=13; /* The hotfix delegates this test to the script. */
    assert(dialog_reply_available(&state,&dlg,&rows[1]));
}

static void check_qintarra(void)
{
    char* gate="lf1 1, pa -6613, gf2002 0";
    DialogFileEntry rows[] = {
        reply(16,5,gate,46,NULL), reply(17,-4,gate,46,NULL),
        { .num=45 }, reply(46,5,NULL,-7,NULL), reply(47,-4,NULL,-7,NULL),
    };
    DialogFile dlg = { .path="dlg\\01082Qintarra_guards.dlg", .entries=rows, .entries_length=5 };
    rows[3].iq = 0; /* NPC line 46 in the original game */
    dialog_repair_campaign_routes(&dlg);
    assert(rows[0].response_val==46 && rows[1].response_val==46);
    rows[3].iq = 5;
    rows[4].response_val = -8;
    dialog_repair_campaign_routes(&dlg);
    assert(rows[0].response_val==46 && rows[1].response_val==46);
    rows[4].response_val = -7;
    dialog_repair_campaign_routes(&dlg);
    assert(rows[0].response_val==45 && rows[1].response_val==45);
    assert(rows[0].conditions==gate && rows[1].conditions==gate);
    assert(rows[3].response_val==-7 && rows[4].response_val==-7);
}

static void check_theo(void)
{
    DialogFileEntry rows[] = {
        reply(65,5,"tr3 -1",72,"et3 177"), reply(66,-4,"tr3 -1",73,"et3 177"),
        { .num=72 }, reply(73,1,NULL,72,NULL), reply(76,-4,"tr3 -1",72,"et3 177"),
        { .num=177 }, { .num=177 },
    };
    DialogFile dlg = { .path="dlg\\01718Theo_Brightstart.dlg", .entries=rows, .entries_length=7 };
    dialog_repair_campaign_routes(&dlg); /* duplicate target */
    assert(rows[1].response_val==73);
    dlg.entries_length=6;
    dialog_repair_campaign_routes(&dlg);
    dialog_repair_campaign_routes(&dlg); /* already corrected by UAP */
    assert(rows[1].response_val==72 && !strcmp(rows[1].actions,"et3 177"));
}

int main(void)
{
    SCRIPT_CHECKS
    check_thorvald();
    check_spectacles(false);
    check_spectacles(true);
    check_myrth();
    check_qintarra();
    check_theo();
    DialogFileEntry rows[21] = {0};
    DialogFile dlg = { .path="dlg\\02025Panarii_Acolyte.dlg", .entries=rows, .entries_length=21 };
    for (int i=0; i<21; ++i) rows[i].num=i+1;
    rows[1] = reply(2,5,"me 0",8,NULL);
    rows[3] = reply(4,-4,"me 0",-8,NULL);
    rows[10] = reply(11,-4,NULL,14,NULL);
    rows[3].actions = "custom";
    dialog_repair_campaign_routes(&dlg);
    assert(rows[3].response_val == -8);
    rows[3].actions = NULL;
    module = "Vormantown";
    dialog_repair_campaign_routes(&dlg);
    assert(rows[3].response_val == -8);
    module = "Arcanum";
    dialog_repair_campaign_routes(&dlg);
    assert(rows[3].response_val == 8 && rows[10].response_val == 14);

    char data[1024] = "{1}{start}{}{}{}{}{}\r\n"
        "{36}{a}{}{5}{gf2679 1}{52}{}\r\n{37}{b}{}{5}{gf2680 1}{62}{}\r\n"
        "{38}{c}{}{-4}{gf2679 1}{52}{}\r\n{39}{d}{}{-4}{gf2680 1}{62}{}\r\n"
        "{58}{e}{}{5}{}-6}{$$-500, gf2678 1, fl 61}\r\n{59}{f}{}{-4}{}{-6}{$$-500, gf2678 1, fl 61}\r\n"
        "{68}{g}{}{5}{}{-2}{$$-500, gf2677 1, fl 71}\r\n{69}{h}{}{-4}{}{-2}{$$-500, gf2677 1, fl 71}\r\n"
        "{71}{end}{}{}{}{}{}\r\n";
    assert(!dialog_repair_warden(data, strlen(data)+1));
    assert(dialog_repair_warden(data, sizeof(data)));
    assert(!strcmp(data, "{1}{start}{}{}{}{}{}\r\n"
        "{36}{a}{}{5}{gf2678 0, gf2679 1}{52}{}\r\n{37}{b}{}{5}{gf2677 0, gf2680 1}{62}{}\r\n"
        "{38}{c}{}{-4}{gf2678 0, gf2679 1}{52}{}\r\n{39}{d}{}{-4}{gf2677 0, gf2680 1}{62}{}\r\n"
        "{58}{e}{}{5}{}{-2}{$$-500, gf2678 1}\r\n{59}{f}{}{-4}{}{-2}{$$-500, gf2678 1}\r\n"
        "{68}{g}{}{5}{}{-7}{$$-500, gf2677 1}\r\n{69}{h}{}{-4}{}{-7}{$$-500, gf2677 1}\r\n"
        "{71}{end}{}{}{}{}{}\r\n"));
    puts("PASS: campaign scripts, Caladon, prison warden, Thorvald, Myrth, Qintarra and Theo");
}
'''.replace('SCRIPT_CHECKS', '\n    '.join(checks))

with tempfile.TemporaryDirectory() as tmp:
    source = Path(tmp) / 'routes.c'
    binary = Path(tmp) / 'routes'
    source.write_text(code)
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-std=c17', '-Wall', '-Wextra',
                    '-I', game, source, root / 'shared/world_updates_codec.c', '-o', binary], check=True)
    subprocess.run([binary], check=True)

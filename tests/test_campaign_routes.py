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
    return re.search(rf'(?ms)^static (?:void|bool) {name}\([^;]*?\n\{{\n.*?^\}}', source)[0]


assert 'script_repair_campaign_code(script_id, script_cache_entries[cache_entry_id].file);' in script
assert 'dialog_prepare_warden(stream, dialog->path);' in dialog
assert 'dialog_repair_acolyte(&dialog);' in dialog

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
#include <assert.h>
#include <stdio.h>
#include <strings.h>
#include "modern_campaign_resource.h"
#define SDL_strcasecmp strcasecmp
#define TIG_MAX_PATH 260
typedef int ScriptFlags, DateTime, TigTextEncoding;
static const char* module = "Arcanum";
static const char* gamelib_current_module_name_get(void) { return module; }
''' + types[types.index('typedef struct ScriptAction'):types.index('typedef struct ScriptHeader')] + repair + '\n' + (
    dialog[dialog.index('typedef struct DialogFileEntry'):dialog.index('static void dialog_state_init')]
) + function(dialog, 'dialog_repair_acolyte') + '\n' + function(dialog, 'dialog_repair_warden') + r'''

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

int main(void)
{
    SCRIPT_CHECKS
    DialogFileEntry rows[21] = {0};
    DialogFile dlg = { .path="dlg\\02025Panarii_Acolyte.dlg", .entries=rows, .entries_length=21 };
    rows[1] = (DialogFileEntry){ .num=2, .iq=5, .conditions="me 0", .response_val=8 };
    rows[3] = (DialogFileEntry){ .num=4, .iq=-4, .conditions="me 0", .response_val=-8 };
    rows[7].num = 8;
    rows[10] = (DialogFileEntry){ .num=11, .iq=-4, .response_val=14 };
    rows[3].actions = "custom";
    dialog_repair_acolyte(&dlg);
    assert(rows[3].response_val == -8);
    rows[3].actions = NULL;
    module = "Vormantown";
    dialog_repair_acolyte(&dlg);
    assert(rows[3].response_val == -8);
    module = "Arcanum";
    dialog_repair_acolyte(&dlg);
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
    puts("PASS: Caladon, prison warden, Alexander, Magnus and Shrouded Hills campaign routes");
}
'''.replace('SCRIPT_CHECKS', '\n    '.join(checks))

with tempfile.TemporaryDirectory() as tmp:
    source = Path(tmp) / 'routes.c'
    binary = Path(tmp) / 'routes'
    source.write_text(code)
    subprocess.run([*shlex.split(os.environ.get('CC', 'cc')), '-std=c17', '-Wall', '-Wextra',
                    '-I', game, source, root / 'shared/world_updates_codec.c', '-o', binary], check=True)
    subprocess.run([binary], check=True)

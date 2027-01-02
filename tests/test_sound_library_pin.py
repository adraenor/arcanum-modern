"""The sound library is a fixed, hash-checked release, and an old cached copy is refused."""
import os
from pathlib import Path
import re
import shutil
import subprocess
import tempfile

script = Path(__file__).resolve().parents[1] / 'source/third_party/sdl3_mixer/CMakeLists.txt'
text = script.read_text(encoding='utf-8')
version = re.search(r'ARCANUM_SDL3_MIXER_VERSION "(\d+)\.(\d+)\.(\d+)"', text)
assert version, 'SDL_mixer has no fixed version'
version = tuple(map(int, version.groups()))
# Releases before 3.2.6 write outside a buffer when they decode A-law and mu-law WAV files.
assert version >= (3, 2, 6), version
assert re.search(r'URL_HASH "SHA256=[0-9a-f]{64}"', text) and 'GIT_TAG' not in text, 'SDL_mixer is not pinned by hash'

cmake = os.environ.get('CMAKE') or shutil.which('cmake')
assert cmake, 'CMake is required'


def configure(folder, cached):
    """Run the real script with a cached dependency folder that holds another version."""
    source, build = folder / 'mixer', folder / 'build'
    source.mkdir(parents=True)
    (source / 'CMakeLists.txt').write_text(
        'cmake_minimum_required(VERSION 3.13)\n'
        f'project(SDL3_mixer VERSION {".".join(map(str, cached))} LANGUAGES NONE)\n')
    top = folder / 'top'
    (top / 'sdl3_mixer').mkdir(parents=True)
    shutil.copy(script, top / 'sdl3_mixer/CMakeLists.txt')
    (top / 'CMakeLists.txt').write_text(
        'cmake_minimum_required(VERSION 3.13)\nproject(top LANGUAGES NONE)\nadd_subdirectory(sdl3_mixer)\n')
    return subprocess.run([cmake, '-S', str(top), '-B', str(build), f'-DFETCHCONTENT_SOURCE_DIR_SDL3_MIXER={source}'],
                          capture_output=True, text=True)


with tempfile.TemporaryDirectory(prefix='renaissance-sound-library-') as temporary:
    good = configure(Path(temporary) / 'good', version)
    assert good.returncode == 0, good.stderr
    old = configure(Path(temporary) / 'old', (3, 2, 2))
    assert old.returncode != 0 and 'holds version 3.2.2' in ' '.join(old.stderr.split()), old.stderr
print('PASS: SDL_mixer is pinned by SHA-256 and an older cached copy is refused')

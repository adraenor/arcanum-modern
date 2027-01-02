include(FetchContent)

set(BUILD_SHARED_LIBS OFF)

set(SDLMIXER_AIFF OFF)
set(SDLMIXER_VOC OFF)
set(SDLMIXER_AU OFF)
set(SDLMIXER_FLAC_LIBFLAC OFF)
set(SDLMIXER_FLAC_DRFLAC OFF)
set(SDLMIXER_GME OFF)
set(SDLMIXER_MOD_XMP OFF)
set(SDLMIXER_MP3_MPG123 OFF)
set(SDLMIXER_MIDI_TIMIDITY OFF)
set(SDLMIXER_OPUS OFF)
set(SDLMIXER_VORBIS_STB OFF)
set(SDLMIXER_VORBIS_VORBISFILE OFF)
set(SDLMIXER_WAVPACK OFF)

if(POLICY CMP0135)
    cmake_policy(SET CMP0135 NEW)
endif()

# The official release archive, checked before it is unpacked.
set(ARCANUM_SDL3_MIXER_VERSION "3.2.6")
FetchContent_Declare(SDL3_mixer
    URL "https://github.com/libsdl-org/SDL_mixer/releases/download/release-${ARCANUM_SDL3_MIXER_VERSION}/SDL3_mixer-${ARCANUM_SDL3_MIXER_VERSION}.tar.gz"
    URL_HASH "SHA256=21ae2d101350e0aae075383c01a51aa5a66f18bf87181fd83df1707926b50569"
    TIMEOUT 300
)

FetchContent_MakeAvailable(SDL3_mixer)

# ARCANUM_DEPENDENCY_CACHE can still hold an older copy.
get_directory_property(sdl3_mixer_version DIRECTORY "${sdl3_mixer_SOURCE_DIR}" DEFINITION PROJECT_VERSION)
if(NOT sdl3_mixer_version VERSION_EQUAL ARCANUM_SDL3_MIXER_VERSION)
    message(FATAL_ERROR "SDL_mixer ${ARCANUM_SDL3_MIXER_VERSION} is required, but ${sdl3_mixer_SOURCE_DIR} holds version ${sdl3_mixer_version}. Delete that folder and configure again.")
endif()

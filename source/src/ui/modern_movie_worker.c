#include "ui/modern_movie_worker.h"

#include <stdatomic.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#ifdef _WIN32
#include <windows.h>
#include <process.h>
#else
#include <pthread.h>
#endif
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>

// Folders beside the loose replacement, by picture height, and then the loose file.
static const char* const movie_file_folders[MOVIE_FILE_VARIANTS] = { "800/", "1080/", "1440/", "" };

struct MovieFile {
    char* paths[MOVIE_FILE_VARIANTS];
    int variant;
    int sound_track;
    int64_t texture_limit;
    int output_width;
    int output_height;

    atomic_int state;
    bool usable;
    const char* problems[MOVIE_FILE_VARIANTS];

    AVFormatContext* format;
    // At most one sound and one picture packet, read during the check.
    AVPacket* packets[2];
    int packet_count;
    int packet_next;
};

// A blocked system call cannot be cancelled. No SDL code or state belongs to
// this worker, which may outlive SDL_Quit. Only a terminal CAS transfers ownership.
static atomic_bool movie_file_busy;

static int movie_file_interrupted(void* context)
{
    MovieFile* file = context;
    return atomic_load(&file->state) == MOVIE_FILE_ABANDONED;
}

static void movie_file_clear(MovieFile* file)
{
    for (int i = 0; i < file->packet_count; i++) {
        av_packet_free(&file->packets[i]);
    }
    file->packet_count = 0;
    avformat_close_input(&file->format);
}

void movie_file_close(MovieFile* file)
{
    if (file == NULL) {
        return;
    }
    movie_file_clear(file);
    for (int i = 0; i < MOVIE_FILE_VARIANTS; i++) {
        free(file->paths[i]);
    }
    free(file);
}

// The first picture stream and the last matching sound stream, as in the player.
static AVStream* movie_file_stream(MovieFile* file, enum AVMediaType type)
{
    AVStream* found = NULL;
    for (unsigned i = 0; i < file->format->nb_streams; i++) {
        AVStream* stream = file->format->streams[i];
        if (stream->codecpar->codec_type == type
            && (type == AVMEDIA_TYPE_VIDEO ? found == NULL : stream->id == file->sound_track)) {
            found = stream;
        }
    }
    return found;
}

// Opens the file and checks its header. Returns why it is unusable, or NULL.
static const char* movie_file_header(MovieFile* file)
{
    file->format = avformat_alloc_context();
    if (file->format == NULL) {
        return "memory";
    }
    file->format->interrupt_callback = (AVIOInterruptCB) { movie_file_interrupted, file };
    if (avformat_open_input(&file->format, file->paths[file->variant], NULL, NULL) < 0) {
        return "format";
    }

    AVStream* video = movie_file_stream(file, AVMEDIA_TYPE_VIDEO);
    if (video == NULL) {
        return "no picture";
    }
    if (file->texture_limit > 0
        && (video->codecpar->width > file->texture_limit || video->codecpar->height > file->texture_limit)) {
        return "too large for the renderer";
    }

    // The last picture must lie inside the file. The index counts from the
    // Bink header, which some files keep behind a prefix.
    int count = avformat_index_get_entries_count(video);
    const AVIndexEntry* first = avformat_index_get_entry(video, 0);
    const AVIndexEntry* last = avformat_index_get_entry(video, count - 1);
    int64_t prefix = first != NULL ? avio_tell(file->format->pb) - first->pos : 0;
    if (first == NULL || last == NULL || prefix < 0
        || last->pos + last->size > avio_size(file->format->pb) - prefix) {
        return "truncated";
    }
    return NULL;
}

static bool movie_file_decodes(AVStream* stream, const AVPacket* packet)
{
    const AVCodec* codec = avcodec_find_decoder(stream->codecpar->codec_id);
    AVCodecContext* context = codec != NULL ? avcodec_alloc_context3(codec) : NULL;
    AVFrame* frame = av_frame_alloc();
    bool ok = false;
    if (context != NULL && frame != NULL
        && avcodec_parameters_to_context(context, stream->codecpar) >= 0
        && avcodec_open2(context, codec, NULL) >= 0
        && avcodec_send_packet(context, packet) >= 0) {
        int result = avcodec_receive_frame(context, frame);
        ok = result >= 0
            || (result == AVERROR(EAGAIN) && stream->codecpar->codec_type == AVMEDIA_TYPE_AUDIO);
    }
    av_frame_free(&frame);
    avcodec_free_context(&context);
    return ok;
}

// Decodes up to the first picture and keeps those packets for playback, so the
// player neither reopens nor rereads the file.
static bool movie_file_first_picture(MovieFile* file)
{
    AVStream* video = movie_file_stream(file, AVMEDIA_TYPE_VIDEO);
    AVStream* audio = movie_file_stream(file, AVMEDIA_TYPE_AUDIO);
    while (file->packet_count < (int)(sizeof(file->packets) / sizeof(file->packets[0]))) {
        AVPacket* packet = av_packet_alloc();
        if (packet == NULL) {
            return false;
        }
        file->packets[file->packet_count++] = packet;

        AVStream* stream;
        do {
            av_packet_unref(packet);
            if (av_read_frame(file->format, packet) < 0) {
                return false;
            }
            stream = file->format->streams[packet->stream_index];
        } while (stream != video && stream != audio);

        if ((packet->flags & AV_PKT_FLAG_CORRUPT) != 0 || !movie_file_decodes(stream, packet)) {
            return false;
        }
        if (stream == video) {
            return true;
        }
    }
    return false;
}

// Probe regular files only, including UTF-8 paths on Windows.
static bool movie_file_regular(const char* path)
{
#ifdef _WIN32
    int length = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, NULL, 0);
    if (!length) return false;
    wchar_t* wide = malloc((size_t)length * sizeof(*wide));
    struct _stat64 info;
    bool regular = wide != NULL
        && MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, path, -1, wide, length)
        && _wstat64(wide, &info) == 0 && (info.st_mode & _S_IFMT) == _S_IFREG;
    free(wide);
    return regular;
#else
    struct stat info;
    return stat(path, &info) == 0 && S_ISREG(info.st_mode);
#endif
}

#ifndef MOVIE_FILE_REGULAR
#define MOVIE_FILE_REGULAR movie_file_regular
#endif

// Letterboxing scales by the smaller ratio, so one filled side is enough.
static bool movie_file_fills_output(MovieFile* file)
{
    AVCodecParameters* video = movie_file_stream(file, AVMEDIA_TYPE_VIDEO)->codecpar;
    return video->width >= file->output_width || video->height >= file->output_height;
}

// Leaves a usable file open. If asked, a file that the screen would enlarge
// is only noted there.
static bool movie_file_try(MovieFile* file, int variant, bool* enlarged)
{
    file->variant = variant;
    if (movie_file_interrupted(file) || !MOVIE_FILE_REGULAR(file->paths[variant]) || movie_file_interrupted(file)) {
        return false;
    }
    const char* problem = movie_file_header(file);
    if (problem == NULL && enlarged != NULL && !movie_file_fills_output(file)) {
        *enlarged = true;
    } else if (problem == NULL && movie_file_first_picture(file)) {
        return true;
    } else {
        file->problems[variant] = problem != NULL ? problem : "first picture";
    }
    movie_file_clear(file);
    return false;
}

// The smallest size that fills the screen, else the largest one, else the loose file.
static bool movie_file_check(MovieFile* file)
{
    bool enlarged[MOVIE_FILE_LOOSE] = { false };
    for (int i = 0; i < MOVIE_FILE_LOOSE; i++) {
        if (movie_file_try(file, i, &enlarged[i])) return true;
    }
    for (int i = MOVIE_FILE_LOOSE - 1; i >= 0; i--) {
        if (enlarged[i] && movie_file_try(file, i, NULL)) return true;
    }
    return movie_file_try(file, MOVIE_FILE_LOOSE, NULL);
}

static void movie_file_worker(MovieFile* file)
{
    file->usable = movie_file_check(file);

    int expected = MOVIE_FILE_RUNNING;
    if (atomic_compare_exchange_strong(&file->state, &expected, MOVIE_FILE_DONE)) {
        // The main thread owns the file now. Do not even read it hereafter.
        return;
    }
    // Main already chose the original; this worker owns the abandoned file.
    movie_file_close(file);
    atomic_store(&movie_file_busy, false);
}

#ifdef _WIN32
static unsigned __stdcall movie_file_thread(void* context)
{
    movie_file_worker(context);
    return 0;
}
#else
static void* movie_file_thread(void* context)
{
    movie_file_worker(context);
    return NULL;
}
#endif

static bool movie_file_name_variants(MovieFile* file, const char* path)
{
    const char* slash = strrchr(path, '/');
    int folder = slash != NULL ? (int)(slash + 1 - path) : 0;
    for (int i = 0; i < MOVIE_FILE_VARIANTS; i++) {
        size_t size = strlen(path) + strlen(movie_file_folders[i]) + 1;
        file->paths[i] = malloc(size);
        if (file->paths[i] == NULL) return false;
        snprintf(file->paths[i], size, "%.*s%s%s", folder, path, movie_file_folders[i], path + folder);
    }
    return true;
}

MovieFile* movie_file_start(const char* path, int sound_track, int64_t texture_limit,
    int output_width, int output_height)
{
    bool expected = false;
    if (!atomic_compare_exchange_strong(&movie_file_busy, &expected, true)) return NULL;
    MovieFile* file = calloc(1, sizeof(*file));
    if (file != NULL) {
        atomic_init(&file->state, MOVIE_FILE_RUNNING);
        file->sound_track = sound_track;
        file->texture_limit = texture_limit;
        file->output_width = output_width;
        file->output_height = output_height;
        if (movie_file_name_variants(file, path)) {
#ifdef _WIN32
            uintptr_t thread = _beginthreadex(NULL, 0, movie_file_thread, file, 0, NULL);
            if (thread) {
                CloseHandle((HANDLE)thread);
                return file;
            }
#else
            pthread_attr_t attr;
            if (pthread_attr_init(&attr) == 0) {
                pthread_t thread;
                int result = pthread_attr_setdetachstate(&attr, PTHREAD_CREATE_DETACHED);
                if (result == 0) result = pthread_create(&thread, &attr, movie_file_thread, file);
                pthread_attr_destroy(&attr);
                if (result == 0) return file;
            }
#endif
        }
    }
    movie_file_close(file);
    atomic_store(&movie_file_busy, false);
    return NULL;
}

MovieFileState movie_file_poll(MovieFile* file, bool deadline)
{
    int expected = MOVIE_FILE_RUNNING;
    if (deadline) {
        if (atomic_compare_exchange_strong(&file->state, &expected, MOVIE_FILE_ABANDONED)) {
            // The worker owns the file; do not touch it after this CAS.
            return MOVIE_FILE_ABANDONED;
        }
    } else {
        expected = atomic_load(&file->state);
    }
    if (expected == MOVIE_FILE_DONE) atomic_store(&movie_file_busy, false);
    return expected;
}

bool movie_file_usable(MovieFile* file) { return file->usable; }
const char* movie_file_path(MovieFile* file, int variant) { return file->paths[variant]; }
int movie_file_variant(MovieFile* file) { return file->variant; }
const char* movie_file_problem(MovieFile* file, int variant) { return file->problems[variant]; }

AVFormatContext* movie_file_format(MovieFile* file)
{
    return file->format;
}

int movie_file_read(MovieFile* file, AVPacket* packet)
{
    if (file->packet_next < file->packet_count) {
        av_packet_move_ref(packet, file->packets[file->packet_next++]);
        return 0;
    }
    return av_read_frame(file->format, packet);
}

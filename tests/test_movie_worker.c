/* Race ownership checks without SDL, using the production native worker and
 * actual native launch path. Only the file probe is controllably blocked. */
#undef NDEBUG
#include <assert.h>
#include <stdio.h>
#include <stdatomic.h>
#include <stdbool.h>
#ifdef _WIN32
#include <windows.h>
#else
#include <time.h>
#endif

static bool test_regular(const char* path);
#define MOVIE_FILE_REGULAR test_regular
#include "../source/src/ui/modern_movie_worker.c"
#undef MOVIE_FILE_REGULAR

static atomic_bool entered, release_probe;
static int lookups; // the one worker only

static void delay(void)
{
#ifdef _WIN32
    Sleep(1);
#else
    struct timespec time = { 0, 1000000 };
    nanosleep(&time, NULL);
#endif
}

static bool test_regular(const char* path)
{
    atomic_store(&entered, true);
    while (!atomic_load(&release_probe)) delay();
    // Each size is looked up once, and the loose file last.
    static const char* const expected[] = { "800/missing.bik", "1080/missing.bik", "1440/missing.bik", "missing.bik" };
    assert(strcmp(path, expected[lookups++ % 4]) == 0);
    // Exercise the real path probe on a definitely missing file.
    return movie_file_regular(path);
}

static void wait_true(atomic_bool* value, bool target)
{
    for (int i = 0; i < 5000 && atomic_load(value) != target; ++i) delay();
    assert(atomic_load(value) == target);
}

int main(void)
{
    for (int i = 0; i < 30; ++i) {
        atomic_store(&entered, false);
        atomic_store(&release_probe, false);
        lookups = 0;
        MovieFile* file = movie_file_start("missing.bik", 0, 1024, 800, 600);
        assert(file);
        wait_true(&entered, true);
        assert(movie_file_poll(file, false) == MOVIE_FILE_RUNNING);
        assert(!movie_file_start("second.bik", 0, 1024, 800, 600));
        if (i % 2 == 0) {
            // Main wins terminal CAS; no subsequent access to file.
            assert(movie_file_poll(file, true) == MOVIE_FILE_ABANDONED);
            assert(!movie_file_start("second.bik", 0, 1024, 800, 600));
            atomic_store(&release_probe, true);
            wait_true(&movie_file_busy, false);
        } else {
            // Worker wins terminal CAS; main owns and frees the result.
            atomic_store(&release_probe, true);
            for (int n = 0; n < 5000 && atomic_load(&file->state) != MOVIE_FILE_DONE; ++n) delay();
            assert(movie_file_poll(file, true) == MOVIE_FILE_DONE);
            assert(!movie_file_usable(file) && lookups == 4);
            movie_file_close(file);
        }
    }
    puts("PASS: native file worker, both terminal CAS orders, one worker maximum");
    return 0;
}

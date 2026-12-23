// Satchel's own fonts, inside the program (Linux and Windows): an update takes nothing but the
// program out of its package, so what lies beside it can't be counted on. On macOS the whole
// Satchel.app is replaced, and the fonts are files in its Resources.
//
// `ui` loads a font from a path and has no call that takes one from memory, so each system gives
// this file's fonts a path that isn't on any disk. src/view/fonts.blood asks for it.

#if defined(__linux__) && !defined(_GNU_SOURCE)
#define _GNU_SOURCE
#endif
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static const uint8_t regular[] = {
#embed "fonts/Inter-Regular.ttf"
};
static const uint8_t medium[] = {
#embed "fonts/Inter-Medium.ttf"
};
static const uint8_t semibold[] = {
#embed "fonts/Inter-SemiBold.ttf"
};
static const uint8_t tabular[] = {
#embed "fonts/Inter-Tabular.ttf"
};

#define FONTS 4u
static const struct { const uint8_t *at; uint32_t len; } fonts[FONTS] = {
    { regular, sizeof regular }, { medium, sizeof medium }, { semibold, sizeof semibold }, { tabular, sizeof tabular },
};

#if defined(__linux__)

#include <errno.h>
#include <sys/mman.h>
#include <unistd.h>

#ifndef MFD_NOEXEC_SEAL
#define MFD_NOEXEC_SEAL 0x0008u
#endif

// Font `which` as a file in memory that only this process has: its descriptor, or -1. It stays open:
// FreeType opens the font again for every size.
static int in_memory(uint32_t which) {
    static int made[FONTS]; // one more than the descriptor; 0 is none yet
    if (made[which] != 0) return made[which] - 1;
    int fd = memfd_create("satchel-font", MFD_CLOEXEC | MFD_NOEXEC_SEAL);
    // Linux before 6.3 doesn't know the second flag, and some later ones insist on it.
    if (fd < 0 && errno == EINVAL) fd = memfd_create("satchel-font", MFD_CLOEXEC);
    if (fd < 0) return -1;
    for (uint32_t done = 0; done < fonts[which].len;) {
        ssize_t n = write(fd, fonts[which].at + done, fonts[which].len - done);
        if (n < 0 && errno == EINTR) continue;
        if (n <= 0) { close(fd); return -1; }
        done += (uint32_t)n;
    }
    made[which] = fd + 1;
    return fd;
}

// Writes the path of font `which` into `out` and returns its length; 0 when there's none to be had.
// Called on the thread that draws, like everything that loads a font.
uint64_t satchel_font_path(uint32_t which, uint8_t *out, size_t cap) {
    int fd = which < FONTS ? in_memory(which) : -1;
    if (fd < 0) return 0;
    int n = snprintf((char *)out, cap, "/proc/self/fd/%d", fd);
    return n > 0 && (size_t)n < cap ? (uint64_t)n : 0;
}

#elif defined(_WIN32)

#ifndef WIN32_LEAN_AND_MEAN
#define WIN32_LEAN_AND_MEAN
#endif
#include <windows.h>
#include <unknwn.h>
#include <wchar.h>

// Windows has no files in memory. DirectWrite does have fonts in memory, but `ui` only ever asks it
// for a font by its path (CreateFontFileReference). So `ui` gets its DirectWrite from the function
// below, which stands in for the system's of the same name, and that DirectWrite answers these paths
// itself. When anything here fails they are paths to nothing, and text is in another font.
#define NAME L"satchel:/font/"
#define NAME_LEN (sizeof NAME / sizeof(WCHAR) - 1)

uint64_t satchel_font_path(uint32_t which, uint8_t *out, size_t cap) {
    int n = which < FONTS ? snprintf((char *)out, cap, "satchel:/font/%u", (unsigned)which) : 0;
    return n > 0 && (size_t)n < cap ? (uint64_t)n : 0;
}

// DirectWrite's header has no C half. These are the places in IDWriteFactory5's table, and in
// IDWriteInMemoryFontFileLoader's, of what's called here (dwrite.h, dwrite_3.h).
enum { CREATE_FONT_FILE_REFERENCE = 7, REGISTER_FONT_FILE_LOADER = 13, CREATE_IN_MEMORY_LOADER = 44 };
enum { CREATE_IN_MEMORY_REFERENCE = 4 };
static const GUID FACTORY5 = { 0x958db99a, 0xbe2a, 0x4f09, { 0xaf, 0x7d, 0x65, 0x18, 0x98, 0x03, 0xd1, 0xd3 } };

typedef struct { void **does; } Object;
typedef HRESULT(WINAPI *Create)(int kind, const GUID *iid, IUnknown **out);
typedef HRESULT(STDMETHODCALLTYPE *FromPath)(Object *factory, const WCHAR *path, const FILETIME *written, IUnknown **out);
typedef HRESULT(STDMETHODCALLTYPE *Register)(Object *factory, Object *loader);
typedef HRESULT(STDMETHODCALLTYPE *MakeLoader)(Object *factory, Object **out);
typedef HRESULT(STDMETHODCALLTYPE *FromMemory)(Object *loader, Object *factory, const void *data, UINT32 len, IUnknown *owner, IUnknown **out);

// More than any version of the factory has.
#define PLACES 128u
static void *taught[PLACES];
static FromPath from_path;
static Object *loader;

static HRESULT STDMETHODCALLTYPE font_from(Object *factory, const WCHAR *path, const FILETIME *written, IUnknown **out) {
    if (path && wcsncmp(path, NAME, NAME_LEN) == 0) {
        uint32_t which = (uint32_t)(path[NAME_LEN] - L'0');
        if (which >= FONTS || path[NAME_LEN + 1] != 0) return E_INVALIDARG;
        return ((FromMemory)loader->does[CREATE_IN_MEMORY_REFERENCE])(loader, factory, fonts[which].at, fonts[which].len, NULL, out);
    }
    return from_path(factory, path, written, out);
}

// Has `factory` answer Satchel's paths: it gets a table of its own, the system's with one entry changed.
static void teach(Object *factory) {
    if (factory->does == taught) return;
    Object *five = NULL;
    HRESULT(STDMETHODCALLTYPE *ask)(Object *, const GUID *, void **) = (HRESULT(STDMETHODCALLTYPE *)(Object *, const GUID *, void **))factory->does[0];
    // Windows 10 1703 and later have it.
    if (FAILED(ask(factory, &FACTORY5, (void **)&five)) || !five) return;
    // `five` and the loader are kept: `ui` makes a factory for every window, and each is this one again.
    Object *made = NULL;
    if (FAILED(((MakeLoader)five->does[CREATE_IN_MEMORY_LOADER])(five, &made)) || !made) return;
    if (FAILED(((Register)five->does[REGISTER_FONT_FILE_LOADER])(five, made))) return;
    // The table ends somewhere in the system's read-only data: copy no further than that goes.
    MEMORY_BASIC_INFORMATION in;
    if (!VirtualQuery(factory->does, &in, sizeof in)) return;
    size_t there = (size_t)((const uint8_t *)in.BaseAddress + in.RegionSize - (const uint8_t *)factory->does) / sizeof(void *);
    if (there <= CREATE_IN_MEMORY_LOADER) return;
    memcpy(taught, factory->does, (there < PLACES ? there : PLACES) * sizeof(void *));
    from_path = (FromPath)taught[CREATE_FONT_FILE_REFERENCE];
    taught[CREATE_FONT_FILE_REFERENCE] = (void *)font_from;
    loader = made;
    factory->does = taught;
}

// The linker takes this for `ui`'s DWriteCreateFactory, before it looks in dwrite.lib.
HRESULT WINAPI DWriteCreateFactory(int kind, const GUID *iid, IUnknown **out) {
    static Create real;
    if (!real) {
        HMODULE system = LoadLibraryExW(L"dwrite.dll", NULL, LOAD_LIBRARY_SEARCH_SYSTEM32);
        if (system) real = (Create)(void *)GetProcAddress(system, "DWriteCreateFactory");
        if (!real) return HRESULT_FROM_WIN32(GetLastError());
    }
    HRESULT hr = real(kind, iid, out);
    if (SUCCEEDED(hr) && *out) teach((Object *)*out);
    return hr;
}

#endif

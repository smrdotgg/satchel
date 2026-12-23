// Linked into the Linux package (scripts/package.sh), so it starts where glibc is older than the
// build machine's.
//
// A program built against glibc 2.38 or later asks for that glibc by name when it calls these three,
// and doesn't start at all on Ubuntu 22.04 or Debian 12. Nothing in Satchel needs what the new ones
// changed (how fmod reports an error, and strtol reading "0b" numbers in base 0 or 2), so they are
// answered here, from the ones every glibc has. They are hidden: only this program sees them.
#if defined(__x86_64__)
#define FIRST "GLIBC_2.2.5"
#elif defined(__aarch64__)
#define FIRST "GLIBC_2.17"
#else
#error "which glibc was this processor's first?"
#endif

#define OURS __attribute__((visibility("hidden"), used))

double older_fmod(double, double);
float older_fmodf(float, float);
long older_strtol(const char *, char **, int);
__asm__(".symver older_fmod, fmod@" FIRST);
__asm__(".symver older_fmodf, fmodf@" FIRST);
__asm__(".symver older_strtol, strtol@" FIRST);

OURS double fmod(double a, double b) { return older_fmod(a, b); }
OURS float fmodf(float a, float b) { return older_fmodf(a, b); }
OURS long __isoc23_strtol(const char *text, char **end, int base) { return older_strtol(text, end, base); }

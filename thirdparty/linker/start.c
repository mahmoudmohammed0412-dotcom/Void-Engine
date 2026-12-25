// What a library of scripts needs from the C runtime of Visual Studio, which the app does not have.
// The functions themselves are in ucrtbase.dll, a part of Windows.
#include <stddef.h>
#include <stdint.h>

typedef int (*Initializer)(void);
typedef void (*Constructor)(void);
typedef void(__stdcall *TlsCallback)(void *, unsigned long, void *);

__declspec(dllimport) void *__stdcall GetProcessHeap(void);
__declspec(dllimport) void *__stdcall HeapAlloc(void *, unsigned long, size_t);
__declspec(dllimport) int __stdcall HeapFree(void *, unsigned long, void *);
__declspec(dllimport) void __stdcall AcquireSRWLockExclusive(void **);
__declspec(dllimport) void __stdcall ReleaseSRWLockExclusive(void **);

int _fltused = 0x9875;
int __isa_available = 0;

// thread locals

#pragma section(".CRT$XLA", long, read)
#pragma section(".CRT$XLZ", long, read)
#pragma section(".CRT$XIA", long, read)
#pragma section(".CRT$XIZ", long, read)
#pragma section(".CRT$XCA", long, read)
#pragma section(".CRT$XCZ", long, read)
#pragma section(".rdata$T", long, read)
#pragma comment(linker, "/merge:.CRT=.rdata")

__declspec(allocate(".CRT$XLA")) TlsCallback __xl_a = 0;
__declspec(allocate(".CRT$XLZ")) TlsCallback __xl_z = 0;
__declspec(allocate(".CRT$XIA")) Initializer __xi_a[] = {0};
__declspec(allocate(".CRT$XIZ")) Initializer __xi_z[] = {0};
__declspec(allocate(".CRT$XCA")) Constructor __xc_a[] = {0};
__declspec(allocate(".CRT$XCZ")) Constructor __xc_z[] = {0};

unsigned long _tls_index = 0;
#pragma data_seg(".tls")
char _tls_start = 0;
#pragma data_seg(".tls$ZZZ")
char _tls_end = 0;
#pragma data_seg()

typedef struct {
    uint64_t start, end, index, callbacks;
    uint32_t zero, flags;
} TlsDirectory;

__declspec(allocate(".rdata$T")) extern const TlsDirectory _tls_used = {
    (uint64_t)&_tls_start, (uint64_t)&_tls_end, (uint64_t)&_tls_index,
    (uint64_t)(&__xl_a + 1), 0, 0};

// start

int __stdcall _DllMainCRTStartup(void *library, unsigned long reason, void *reserved)
{
    (void)library;
    (void)reserved;
    if (reason != 1)
        return 1;
    for (Initializer *next = __xi_a; next < __xi_z; next++)
        if (*next && (*next)())
            return 0;
    for (Constructor *next = __xc_a; next < __xc_z; next++)
        if (*next)
            (*next)();
    return 1;
}

// A script library stays loaded until the program ends.
int atexit(Constructor function)
{
    (void)function;
    return 0;
}

// The first use of a static variable in C++, one thread at a time.
static void *lock;
int _Init_global_epoch = (int)0x80000000;
__declspec(thread) int _Init_thread_epoch = (int)0x80000000;

void _Init_thread_header(int *once)
{
    AcquireSRWLockExclusive(&lock);
    if (*once != 0) {
        _Init_thread_epoch = _Init_global_epoch;
        ReleaseSRWLockExclusive(&lock);
    }
}

void _Init_thread_footer(int *once)
{
    *once = ++_Init_global_epoch;
    _Init_thread_epoch = _Init_global_epoch;
    ReleaseSRWLockExclusive(&lock);
}

// checks that the compiler adds to C code

uintptr_t __security_cookie = 0x00002B992DDFA232;
uintptr_t __security_cookie_complement = ~0x00002B992DDFA232;

__declspec(noreturn) void __fastfail(unsigned int);

void __security_check_cookie(uintptr_t cookie)
{
    if (cookie != __security_cookie)
        __fastfail(2);
}

__declspec(noreturn) void __report_rangecheckfailure(void) { __fastfail(8); }

int __GSHandlerCheck(void *record, void *frame, void *context, void *dispatcher)
{
    (void)record;
    (void)frame;
    (void)context;
    (void)dispatcher;
    return 1; // the search goes on
}

static void check_nothing(void) {}
Constructor __guard_check_icall_fptr = check_nothing;

// memory of C++

void *allocate(size_t size) { return HeapAlloc(GetProcessHeap(), 0, size); }
void release(void *memory) { HeapFree(GetProcessHeap(), 0, memory); }
void release_sized(void *memory, size_t size)
{
    (void)size;
    release(memory);
}
#pragma comment(linker, "/alternatename:??2@YAPEAX_K@Z=allocate")
#pragma comment(linker, "/alternatename:??3@YAXPEAX@Z=release")
#pragma comment(linker, "/alternatename:??3@YAXPEAX_K@Z=release_sized")

// Lua returns from errors with it, and vcruntime140.dll has it under another name.
#pragma comment(linker, "/alternatename:_setjmp=__intrinsic_setjmp")

// Only its address is used: the type of an error is known by its name.
void *type_info_functions[2];
#pragma comment(linker, "/alternatename:??_7type_info@@6B@=type_info_functions")

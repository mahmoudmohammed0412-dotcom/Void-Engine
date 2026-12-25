# Links scripts in Rust without Visual Studio

The engine app uses these files when it compiles a script in Rust.

- `*.lib`: only the names of the functions in the DLLs of Windows, made from the DLLs themselves
- `start.c`, `start.obj`: how a library starts

To make `start.obj` again, in a "x64 Native Tools" window of Visual Studio:

    cl /c /O2 /GS- /Zl start.c

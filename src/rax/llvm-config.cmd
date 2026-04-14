@echo off
REM llvm-config.cmd - Windows wrapper for llvm-sys
REM Provides the minimal interface that llvm-sys build script needs

if "%1"=="--version" (
    echo 18.1.8
    exit /b 0
)

if "%1"=="--prefix" (
    echo C:\Program Files\LLVM
    exit /b 0
)

if "%1"=="--libdir" (
    echo C:\Program Files\LLVM\lib
    exit /b 0
)

if "%1"=="--includedir" (
    echo C:\Program Files\LLVM\include
    exit /b 0
)

if "%1"=="--bindir" (
    echo C:\Program Files\LLVM\bin
    exit /b 0
)

if "%1"=="--cmakedir" (
    echo C:\Program Files\LLVM\lib\cmake\llvm
    exit /b 0
)

if "%1"=="--libfiles" (
    dir /b "C:\Program Files\LLVM\lib\*.lib" 2>nul
    exit /b 0
)

if "%1"=="--components" (
    echo all
    exit /b 0
)

if "%1"=="--targets-built" (
    echo X86
    exit /b 0
)

if "%1"=="--host-target" (
    echo x86_64-pc-windows-msvc
    exit /b 0
)

if "%1"=="--ldflags" (
    echo -LIBPATH:C:\Program Files\LLVM\lib LLVM-C.lib
    exit /b 0
)

if "%1"=="--cflags" (
    echo -IC:\Program Files\LLVM\include
    exit /b 0
)

if "%1"=="--libs" (
    echo -LC:\Program Files\LLVM\lib -lLLVM-C
    exit /b 0
)

REM For any other query, return empty
echo.
exit /b 0

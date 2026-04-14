# 🏗️ Host Runtime Files

C source files for hosting compiled Axiom systems.

## Contents

- `host.c` - Windows thread host for compiled systems (main runtime)
- `host_array.c` - Array backend host implementation
- `host_linux.c` - Linux-compatible host runtime
- `host_simple.c` - Simplified host for basic testing
- `std_io.c` - Standard I/O library for FFI integration

## Purpose

These C files serve as the runtime environment for compiled Axiom (.ax) programs. They provide:
- Thread management for concurrent systems
- Memory allocation/deallocation
- I/O operations
- FFI (Foreign Function Interface) support

## Usage

The build script (`build.ps1`) automatically links these with compiled object files:

```powershell
.\build.ps1 -Source examples\your_system.ax
```

This produces an executable that combines:
1. Your compiled Axiom system (.obj)
2. The host runtime (host.c → .obj)
3. Required libraries

## Compilation

To manually compile a host file:

```powershell
gcc -c src\host\host.c -o host.obj
```

Then link with your Axiom program:

```powershell
gcc your_system.obj host.obj -o your_system.exe
```

## Platform Support

- **Windows**: `host.c`, `host_array.c`, `host_simple.c`
- **Linux**: `host_linux.c`

## Note

These files are part of the Axiom compiler infrastructure and typically don't need modification.

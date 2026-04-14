# 📦 Binaries Directory

This directory contains compiled Axiom executables.

## Contents

- `axiom_array.exe` - Array backend test executable
- `axiom_beta3.exe` - Beta 3 version executable

## Usage

These are built artifacts from the Axiom compiler pipeline.

### Rebuilding

To rebuild executables, use the build script:

```powershell
.\build.ps1 -Source examples\your_file.ax
```

Or compile manually:

```powershell
python -m src.axc examples\your_file.ax --emit-llvm
# Then link with gcc/clang
```

## Note

These files are build artifacts and may be regenerated at any time.
They are excluded from version control by default.

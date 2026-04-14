# LLVM Installation Guide for RAx Z3 Verification

## Why LLVM is Required

The `z3` Rust crate depends on `z3-sys`, which requires `libclang.dll` to parse C headers and build the Z3 SMT solver bindings. Without LLVM, RAx can only run in **stub mode** (fast compilation, no formal verification).

---

## Installation Options

### Option 1: Official LLVM Installer (Recommended)

1. **Download:**
   - Visit: https://github.com/llvm/llvm-project/releases
   - Download: `LLVM-<version>-win64.exe` (latest stable, e.g., 17.0.6)

2. **Install:**
   - Run the installer
   - **CRITICAL:** Check "Add LLVM to PATH" during installation
   - Install to: `C:\Program Files\LLVM` (default)

3. **Verify:**
   ```powershell
   where.exe clang
   # Should output: C:\Program Files\LLVM\bin\clang.exe
   
   Test-Path "C:\Program Files\LLVM\bin\libclang.dll"
   # Should output: True
   ```

4. **Set Environment Variable:**
   ```powershell
   [System.Environment]::SetEnvironmentVariable("LIBCLANG_PATH", "C:\Program Files\LLVM\bin", "User")
   ```
   **Then restart PowerShell** for the change to take effect.

---

### Option 2: MSYS2 Package Manager

If you already have MSYS2 installed:

```powershell
# Open MSYS2 UCRT64 terminal
pacman -S mingw-w64-ucrt-x86_64-llvm clang

# Add to PATH (in PowerShell):
$env:LIBCLANG_PATH = "C:\msys64\ucrt64\bin"
[System.Environment]::SetEnvironmentVariable("LIBCLANG_PATH", "C:\msys64\ucrt64\bin", "User")
```

---

### Option 3: Scoop Package Manager

If you have Scoop installed:

```powershell
scoop install llvm

# Scoop automatically adds to PATH
# Set LIBCLANG_PATH:
$env:LIBCLANG_PATH = "$env:USERPROFILE\scoop\apps\llvm\current\bin"
[System.Environment]::SetEnvironmentVariable("LIBCLANG_PATH", "$env:USERPROFILE\scoop\apps\llvm\current\bin", "User")
```

---

## Post-Installation Steps

### Step 1: Verify LLVM is Accessible

```powershell
# Check clang is in PATH
where.exe clang
# Expected: C:\Program Files\LLVM\bin\clang.exe

# Check libclang.dll exists
Test-Path "C:\Program Files\LLVM\bin\libclang.dll"
# Expected: True

# Check LIBCLANG_PATH is set
$env:LIBCLANG_PATH
# Expected: C:\Program Files\LLVM\bin
```

### Step 2: Enable Z3 in RAx

Edit `src/rax/Cargo.toml`:

```toml
[dependencies]
logos = "0.14.0"
z3 = "0.12"  # <-- Uncomment this line
```

### Step 3: Build RAx with Full Z3

```powershell
cd "c:\Users\bainb\Desktop\Coding\My Programming Languages\Axiom\src\rax"
cargo build --release
```

**Expected Output:**
```
   Compiling z3-sys v0.8.1
   Compiling z3 v0.12.0
   Compiling axiom_rust v0.1.0
    Finished release [optimized] target(s) in 2m 15s
```

### Step 4: Test First Proof

```powershell
cd "c:\Users\bainb\Desktop\Coding\My Programming Languages\Axiom"
.\src\rax\target\release\axiom_rust.exe examples\ownership_test.ax
```

**Expected Output (Full Z3 Mode):**
```
🔍 Stage 5: Z3 Verification (Full SMT Solver)
  (1 system(s), 3 variable type(s))
  Checking for Global Deadlocks...
  ✓ Proving invariant: queue_size <= buffer_capacity
  ✓ Proving invariant: items_produced >= items_consumed
  ✓ Checking temporal constraint: always(queue_size >= 0)
  
  [OK] All invariants verified (bound=10).
  [OK] No deadlock detected.
  [OK] Safety properties hold.
```

---

## Troubleshooting

### Error: `failed to run custom build command for z3-sys`

**Cause:** `libclang.dll` not found in PATH or LIBCLANG_PATH not set.

**Fix:**
```powershell
# Verify the DLL exists
Test-Path "C:\Program Files\LLVM\bin\libclang.dll"

# Set environment variable
[System.Environment]::SetEnvironmentVariable("LIBCLANG_PATH", "C:\Program Files\LLVM\bin", "User")

# Restart PowerShell and try again
```

### Error: `The code execution cannot proceed because libclang.dll was not found`

**Cause:** LLVM bin directory not in system PATH.

**Fix:**
```powershell
# Add to PATH permanently
$oldPath = [System.Environment]::GetEnvironmentVariable("Path", "User")
$newPath = "$oldPath;C:\Program Files\LLVM\bin"
[System.Environment]::SetEnvironmentVariable("Path", $newPath, "User")

# Or add temporarily for current session
$env:PATH += ";C:\Program Files\LLVM\bin"
```

### Error: `z3-sys build failed: clang not found`

**Cause:** clang.exe not accessible.

**Fix:**
```powershell
# Verify clang location
where.exe clang

# If not found, reinstall LLVM with "Add to PATH" option checked
```

---

## What Z3 Enables

### Current Stub Mode (Fast, No Verification)
```
✅ 72.7ms compilation for 100 rules
❌ No invariant checking
❌ No deadlock detection
❌ No formal proofs
```

### Full Z3 Mode (Slower, Complete Verification)
```
✅ ~500ms compilation for 100 rules (still <1s!)
✅ Proves all invariants hold
✅ Detects deadlocks in channel systems
✅ Verifies temporal constraints (always, eventually)
✅ Catches race conditions
✅ Formal safety guarantees
```

---

## Performance Expectations

With full Z3 enabled, expect:

| Test Size | Stub Mode | Full Z3 Mode | Python Prototype |
|-----------|-----------|--------------|------------------|
| 1 rule    | 23.4ms    | ~150ms       | 653.7ms          |
| 10 rules  | 29.7ms    | ~250ms       | 827.0ms          |
| 50 rules  | 34.6ms    | ~450ms       | 1590.8ms         |
| 100 rules | 72.7ms    | ~650ms       | 2243.2ms         |

**Still 3-4x faster than Python, but with FORMAL VERIFICATION!**

---

## Alternative: Skip Z3, Enable Inkwell

If you want native code generation **before** full Z3, we can:

1. Keep Z3 in stub mode (fast compilation)
2. Enable `inkwell` crate for LLVM IR → native binary
3. Get `.exe` files immediately
4. Add full Z3 later

**Trade-off:** Fast native binaries without formal proofs (for now).

---

## Next Steps

1. **Install LLVM** using one of the options above
2. **Verify installation** with `where.exe clang`
3. **Notify me** when ready, and I'll:
   - Uncomment `z3 = "0.12"` in Cargo.toml
   - Build RAx with full Z3
   - Run the first formal verification test
   - Prove invariants on `ownership_test.ax`

---

## Verification Checklist

After installation, run these checks:

- [ ] `where.exe clang` returns path
- [ ] `Test-Path "C:\Program Files\LLVM\bin\libclang.dll"` returns `True`
- [ ] `$env:LIBCLANG_PATH` is set to LLVM bin directory
- [ ] `cargo build --release` succeeds in `src/rax/`
- [ ] `ownership_test.ax` compiles with Z3 verification output

---

**Once LLVM is installed, RAx will gain its "Logical Consciousness" - the ability to formally prove that code is correct, not just compile it fast.** 🧠✨

# build.ps1 — Axiom full pipeline build script
# Usage:
#   .\build.ps1                        # compile channels_test.ax → .exe
#   .\build.ps1 -Source examples\always_safe.ax
#   .\build.ps1 -CheckOnly             # solver only, no codegen
#   .\build.ps1 -Test                  # run full test suite

param(
    [string]$Source     = "examples\channels_test.ax",
    [string]$CSource    = "",  # Optional C source file to compile and link
    [switch]$CheckOnly  = $false,
    [switch]$Test       = $false,
    [int]   $Bound      = 20,
    [ValidateSet("Windows", "Linux")][string]$TargetOS = "Windows"
)

# Set default target triple based on OS
$Target = "x86_64-pc-windows-gnu"
if ($TargetOS -eq "Linux") {
    $Target = "x86_64-unknown-linux-gnu"
}

# Select host C file based on target OS
$HostFile = "src\host\host.c"
if ($TargetOS -eq "Linux") {
    $HostFile = "src\host\host_linux.c"
}

$ErrorActionPreference = "Stop"
$Root = $PSScriptRoot

function Write-Step($msg) {
    Write-Host "`n$msg" -ForegroundColor Cyan
}

function Write-Ok($msg) {
    Write-Host "  OK  $msg" -ForegroundColor Green
}

function Write-Err($msg) {
    Write-Host "  ERR $msg" -ForegroundColor Red
}

# ---- Run test suite --------------------------------------------------------
if ($Test) {
    Write-Step "[ Running Test Suite ]"
    & "C:\Users\bainb\AppData\Local\Programs\Python\Python312\python.exe" -m tests.run_all
    exit $LASTEXITCODE
}

# ---- Stage 1+2: Solver verification (always runs) -------------------------
Write-Step "[ Stage 1+2 ] Parsing + Verification"

$axcArgs = @($Source, "--bound", $Bound, "--target", $Target)
if ($CheckOnly) { $axcArgs += "--check-only" }
else            { $axcArgs += "--emit-llvm"  }

& "C:\Users\bainb\AppData\Local\Programs\Python\Python312\python.exe" -m src.axc @axcArgs
if ($LASTEXITCODE -ne 0) {
    Write-Err "Axiom verification failed (exit $LASTEXITCODE). Aborting."
    exit $LASTEXITCODE
}

if ($CheckOnly) {
    Write-Ok "Check-only mode - done."
    exit 0
}

# ---- Stage 3: Link with host.c → .exe -------------------------------------
$BaseName  = [System.IO.Path]::GetFileNameWithoutExtension($Source)
$Dir       = [System.IO.Path]::GetDirectoryName($Source)
$ObjFile   = Join-Path $Dir "$BaseName.obj"

$ExeName = "axiom_run.exe"
if ($TargetOS -eq "Linux") {
    $ExeName = "axiom_run"
}
$ExeFile   = Join-Path $Root $ExeName

Write-Step "[ Stage 4 ] Linking with $($HostFile) -> $($ExeName)"

if (-not (Test-Path $ObjFile)) {
    Write-Err "Object file not found: $ObjFile"
    exit 1
}

# Try gcc (MinGW) first, then clang
$gcc = Get-Command "gcc" -ErrorAction SilentlyContinue
$clang = Get-Command "clang" -ErrorAction SilentlyContinue

if ($gcc) {
    $linker = "gcc"
} elseif ($clang) {
    $linker = "clang"
} else {
    Write-Err "No C compiler found (gcc or clang required for linking). Install MinGW or LLVM."
    exit 1
}

Write-Host "  Linker: $linker"

# BETA-3 Phase 3: Support additional C source files
$linkerInputs = @($HostFile, $ObjFile)
if ($CSource -ne "") {
    Write-Step "[ Stage 3.5 ] Compiling C source: $CSource"
    $CBaseName = [System.IO.Path]::GetFileNameWithoutExtension($CSource)
    $CObjFile = Join-Path $Dir "$CBaseName.obj"
    & $linker "-c" $CSource "-o" $CObjFile
    if ($LASTEXITCODE -ne 0) {
        Write-Err "C compilation failed for $CSource"
        exit 1
    }
    Write-Ok "Compiled: $CObjFile"
    $linkerInputs += $CObjFile
}

$linkerArgs = $linkerInputs + @("-o", $ExeFile, "-lpthread", "-lm")
& $linker @linkerArgs
if ($LASTEXITCODE -ne 0) {
    Write-Err "Linking failed."
    exit 1
}

Write-Ok "Linked: $ExeFile"

# ---- Stage 5: Run the binary -----------------------------------------------
Write-Step "[ Stage 5 ] Executing Axiom binary"
& $ExeFile
Write-Ok "Execution complete."

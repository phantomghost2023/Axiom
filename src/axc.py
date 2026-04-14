"""
axc -- Axiom Compiler  (Alpha-3)
Usage:
    python -m src.axc <file.ax> [options]

Options:
    --emit-llvm       Generate .ll and .obj files via LLVM backend
    --check-only      Frontend + solver only; skip code generation
    --bound <N>       BMC/induction unrolling depth (default: 20)
    --target <triple> LLVM target triple (default: x86_64-pc-windows-gnu)
    --verbose         Dump ALT, Z3 model details, and IR to stdout
"""

import sys
import os
import io

# Force UTF-8 output on Windows so box/check chars don't crash CP1252
if sys.stdout.encoding and sys.stdout.encoding.lower() != 'utf-8':
    sys.stdout = io.TextIOWrapper(sys.stdout.buffer, encoding='utf-8', errors='replace')

# ---- ANSI colour helpers (gracefully degrade on non-TTY) ----
_USE_COLOR = sys.stdout.isatty() or os.environ.get("FORCE_COLOR")

def _c(code, text):
    return f"\033[{code}m{text}\033[0m" if _USE_COLOR else text

def green(t):  return _c("32;1", t)
def red(t):    return _c("31;1", t)
def yellow(t): return _c("33;1", t)
def cyan(t):   return _c("36;1", t)
def bold(t):   return _c("1",    t)


def parse_args(argv):
    args = {
        "file":       None,
        "emit_llvm":  False,
        "check_only": False,
        "bound":      20,
        "target":     "x86_64-pc-windows-gnu",
        "verbose":    False,
    }

    i = 1
    while i < len(argv):
        tok = argv[i]
        if tok == "--emit-llvm":
            args["emit_llvm"] = True
        elif tok == "--check-only":
            args["check_only"] = True
        elif tok == "--verbose":
            args["verbose"] = True
        elif tok == "--bound":
            i += 1
            try:
                args["bound"] = int(argv[i])
            except (IndexError, ValueError):
                print(red("Error: --bound requires an integer argument."))
                sys.exit(2)
        elif tok == "--target":
            i += 1
            if i >= len(argv):
                print(red("Error: --target requires a triple argument."))
                sys.exit(2)
            args["target"] = argv[i]
        elif tok.startswith("--"):
            print(yellow(f"Warning: unknown flag '{tok}' - ignored."))
        else:
            if args["file"] is not None:
                print(red("Error: multiple input files specified."))
                sys.exit(2)
            args["file"] = tok
        i += 1

    return args


def main():
    args = parse_args(sys.argv)

    if args["file"] is None:
        print(__doc__)
        sys.exit(2)

    filename = args["file"]
    if not os.path.exists(filename):
        print(red(f"Error: file not found: {filename}"))
        sys.exit(2)

    with open(filename, 'r') as f:
        code = f.read()

    print(bold(cyan("==============================================")))
    print(bold(cyan("   Axiom Compiler (axc)  |  Alpha-3 Sprint   ")))
    print(bold(cyan("==============================================")))
    print(f"  Target  : {filename}")
    print(f"  Bound   : {args['bound']}")
    print(f"  Triple  : {args['target']}")
    print()

    # ------------------------------------------------------------------
    # Stage 1 -- Frontend: parse .ax -> ALT
    # ------------------------------------------------------------------
    from .compiler import AxiomCompiler, AxiomParseError

    print(bold("[ Stage 1 ] Cognitive Frontend -- Parsing..."))
    try:
        compiler = AxiomCompiler()
        alt = compiler.parse(code)
        print(green("  [OK] Parse passed") + f"  ({len(alt)} top-level node(s))")
    except AxiomParseError as e:
        print(red(f"  [ERR] Parse Error:\n  {e}"))
        sys.exit(2)

    if args["verbose"]:
        print("\n  --- Abstract Logic Tree (ALT) ---")
        for node in alt:
            print(f"  {node}")
        print()

    # ------------------------------------------------------------------
    # Stage 2 -- Middle-End: solver / verifier
    # ------------------------------------------------------------------
    from .solver import AxiomSolver

    print(bold("\n[ Stage 2 ] Logical Middle-End -- Verification..."))
    solver = AxiomSolver(bound=args["bound"])
    all_passed = solver.solve(alt)

    print()
    if all_passed:
        print(green("  [PASS] SYSTEM IS PROVABLY CORRECT."))
    else:
        print(red("  [FAIL] VERIFICATION FAILED -- contradiction or liveness violation detected."))
        sys.exit(1)

    if args["check_only"]:
        sys.exit(0)

    if not args["emit_llvm"]:
        sys.exit(0)

    # ------------------------------------------------------------------
    # Stage 3 -- Backend: LLVM IR + object file
    # ------------------------------------------------------------------
    from .backend import AxiomBackend

    print(bold("\n[ Stage 3 ] Physical Backend -- LLVM Synthesis (O3)..."))
    try:
        backend = AxiomBackend()
        backend.module.triple = args["target"]

        mod = backend.generate(alt)

        ir_filename  = filename.replace(".ax", ".ll")
        obj_filename = filename.replace(".ax", ".obj")

        with open(ir_filename, 'w') as ir_f:
            ir_f.write(str(mod))
        print(green(f"  [OK] LLVM IR  : {ir_filename}"))

        backend.write_object_file(mod, obj_filename)
        print(green(f"  [OK] Object   : {obj_filename}"))

        if args["verbose"]:
            print("\n  --- LLVM IR (first 40 lines) ---")
            for line in str(mod).splitlines()[:40]:
                print(f"  {line}")

    except Exception as e:
        print(red(f"  [ERR] Backend Error: {e}"))
        if args["verbose"]:
            import traceback
            traceback.print_exc()
        sys.exit(3)

    print()
    print(green("  [PASS] Compilation complete."))
    sys.exit(0)


if __name__ == "__main__":
    main()

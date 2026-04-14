"""
tests/run_all.py — Axiom end-to-end test runner.
Run from the project root:
    python -m tests.run_all
"""

import subprocess
import sys
import os

BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EXAMPLES = os.path.join(BASE, "examples")
AXC = [sys.executable, "-m", "src.axc"]

# (filename, expect_pass, description)
SUITE = [
    ("safety_guard.ax",  True,  "Basic limit constraint satisfied"),
    ("paradox.ax",       False, "Contradiction (x=105 but limit x<100)"),
    ("always_safe.ax",   True,  "Inductive always proof (count >= 0)"),
    ("paradox_test.ax",  False, "Inductive step failure (temp+5 breaks temp<100)"),
    ("bmc_test.ax",      True,  "BMC liveness: eventually(progress >= 10)"),
    ("deadlock_test.ax", False, "Deadlock: Pong never receives from Handshake"),
    ("ghost_heap.ax",    True,  "Ghost free injected for un-freed *Float"),
    ("channels_test.ax", True,  "Two-system synchronous channel rendezvous"),
    ("leaky_pointer.ax", False, "Beta-1: Linear pointer overwrite without transfer/deallocation"),
    ("safe_reassign.ax", True,  "Beta-1: Explicit free before pointer reassignment"),
    ("pointer_ffi.ax",   True,  "Beta-3: FFI pointer ownership (borrows/consumes)"),
    ("std_test.ax",      True,  "Beta-3: Standard library with multiple borrows+consumes"),
]

PASS = "\033[32;1m PASS \033[0m"
FAIL = "\033[31;1m FAIL \033[0m"
XFAIL= "\033[33;1mXFAIL\033[0m"
ERR  = "\033[35;1m ERR  \033[0m"


def run_test(ax_file, expect_pass, desc):
    path = os.path.join(EXAMPLES, ax_file)
    if not os.path.exists(path):
        print(f"[{ERR}] {ax_file:<30} — file not found")
        return False

    result = subprocess.run(
        AXC + [path, "--bound", "20"],
        capture_output=True, text=True, cwd=BASE
    )
    exit_ok = (result.returncode == 0)

    if expect_pass and exit_ok:
        status = PASS
        ok = True
    elif not expect_pass and not exit_ok:
        status = XFAIL   # expected failure
        ok = True
    elif expect_pass and not exit_ok:
        status = FAIL
        ok = False
    else:
        status = FAIL    # passed when it should have failed
        ok = False

    print(f"[{status}] {ax_file:<30}  {desc}")
    if not ok:
        # Print last 10 lines of output to help diagnose
        output = (result.stdout + result.stderr).strip()
        for line in output.splitlines()[-10:]:
            print(f"         {line}")
    return ok


def main():
    print("=" * 60)
    print("  Axiom Test Suite")
    print("=" * 60)

    passed = 0
    failed = 0
    for ax_file, expect_pass, desc in SUITE:
        ok = run_test(ax_file, expect_pass, desc)
        if ok:
            passed += 1
        else:
            failed += 1

    print("=" * 60)
    total = passed + failed
    colour = "\033[32;1m" if failed == 0 else "\033[31;1m"
    print(f"  Results: {colour}{passed}/{total} passed\033[0m"
          + (f"  ({failed} unexpected)" if failed else ""))
    print("=" * 60)
    sys.exit(0 if failed == 0 else 1)


if __name__ == "__main__":
    main()

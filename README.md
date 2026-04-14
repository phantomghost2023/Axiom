# Axiom (α) — Self-Synthesizing Logic Language

![Axiom Banner](assets/banners/AXIOM%20Banner.png)

> *"We don't write software. We define the universe in which the solution is the only possible outcome."*

![Axiom Icon](assets/icons/AXIOM%20ICON.png)

---

## 🎯 What is Axiom?

**Axiom** is not just another programming language. It's a **Mathematical Certification Authority** that guarantees software safety before it ever runs.

### Traditional Languages
```
Write code → Run tests → Find bugs → Fix → Repeat → Hope for the best
```

### Axiom
```
Write code → Compiler PROVES safety → Ship with mathematical certainty
```

**No testing. No hoping. No bugs.** Just mathematical truth.

---

## 🎬 Live Demo

### Try It Now (5 Minutes)

**1. Verify a Reactor Controller System:**
```powershell
python -m src.axc examples\demo\reactor_controller.ax --check-only
```

**Expected Output:**
```
==============================================
   Axiom Compiler  |  Verification Engine
==============================================
[ Stage 1 ] Reading source...
  [OK] Source file loaded
[ Stage 2 ] Lexical Analysis...
  [OK] Tokens parsed
[ Stage 3 ] Parsing...
  [OK] Abstract Logic Tree built
[ Stage 4 ] Semantic Analysis...
  [OK] All semantic checks passed
[ Stage 5 ] Z3 Verification...
  Verifying always(target_temp == 300.0)...
    [OK] Base case (t=0) passed.
    [OK] Inductive step passed — property is a proven invariant.
  Verifying always(temperature <= 500.0)...
    [OK] Base case (t=0) passed.
    [OK] Inductive step passed — property is a proven invariant.
  
  [PASS] All systems verified by Z3.
  [OK] ✓ VERIFIED: All properties hold
```

**🎊 Congratulations! You just verified a reactor control system with mathematical proofs!**

### More Examples

**Safety Guard (Basic Constraint):**
```powershell
python -m src.axc examples\safety_guard.ax --check-only
```

**Paradox Detection (Should FAIL):**
```powershell
python -m src.axc examples\paradox.ax --check-only
```

**Concurrent Systems:**
```powershell
python -m src.axc examples\channels_test.ax --check-only
```

**Full Demo:** See [examples/demo/README.md](examples/demo/README.md) for complete walkthrough

---

## ✨ Key Features

| Feature | Description | Status |
|---------|-------------|--------|
| 🔒 **Formal Verification** | Z3 SMT solver proves correctness | ✅ Active |
| ⏱️ **Temporal Logic** | k-induction for infinite-time proofs | ✅ Active |
| 🔄 **Concurrency** | Channel-based message passing | ✅ Active |
| 🛡️ **Deadlock Detection** | BMC finds deadlocks at compile-time | ✅ Active |
| 💾 **Linear Memory** | Auto-freed ghost heap (zero GC) | ✅ Active |
| 📊 **Counter-Examples** | Exact violation traces on failure | ✅ Active |
| ⚡ **LLVM Backend** | Compiles to native executables | ✅ Active |

## 🏭 Industrial Applications

Axiom is ready for:
- 🏭 **Industrial Control Systems** (PLCs, SCADA)
- ✈️ **Flight Controllers** (drones, aircraft)
- 🏥 **Medical Devices** (pumps, monitors)
- 🚗 **Autonomous Vehicles** (braking, steering)
- ⚡ **Power Grids** (reactor control, load balancing)
- 🛰️ **Spacecraft** (orbital mechanics, life support)

---

## 🚀 Get Started

## Quick Start

### Prerequisites
You need one Python installation that has all three packages:
```
pip install z3-solver lark llvmlite
```

The correct interpreter on this machine is:
```
C:\Users\bainb\AppData\Local\Programs\Python\Python312\python.exe
```

Verify it works:
```powershell
C:\Users\bainb\AppData\Local\Programs\Python\Python312\python.exe -c "import z3, lark, llvmlite; print('OK')"
```

---

## Running the Compiler

All commands run from the project root:
```
C:\Users\bainb\Desktop\Coding\My Programming Languages\Axiom
```

### Verify a single file (solver only, no codegen)
```powershell
python -m src.axc examples\safety_guard.ax --check-only
python -m src.axc examples\paradox.ax --check-only        # should FAIL
python -m src.axc examples\always_safe.ax --check-only
python -m src.axc examples\bmc_test.ax --check-only
python -m src.axc examples\channels_test.ax --check-only
python -m src.axc examples\deadlock_test.ax --check-only  # should FAIL
python -m src.axc examples\ghost_heap.ax --check-only
python -m src.axc examples\paradox_test.ax --check-only   # should FAIL
```

### Compile to LLVM IR + object file
```powershell
python -m src.axc examples\channels_test.ax --emit-llvm
# Produces: examples\channels_test.ll  +  examples\channels_test.obj
```

### Full pipeline: .ax → .exe (requires gcc/MinGW or clang)
```powershell
.\build.ps1 -Source examples\channels_test.ax
# Produces: axiom_run.exe  — then runs it automatically
```

### Run the full test suite
```powershell
python -m tests.run_all
```

### CLI flags
| Flag | Description |
|------|-------------|
| `--check-only` | Parse + solve only; skip LLVM codegen |
| `--emit-llvm` | Generate `.ll` and `.obj` files |
| `--bound <N>` | BMC/induction unrolling depth (default: 20) |
| `--target <triple>` | LLVM target triple (default: x86_64-pc-windows-gnu) |
| `--verbose` | Dump ALT nodes and first 40 lines of IR |

---

## Project Structure

```
Axiom/
├── src/
│   ├── compiler.py     # Lark parser → Abstract Logic Tree (ALT)
│   ├── solver.py       # Z3 SMT verification engine
│   ├── backend.py      # llvmlite LLVM IR code generation
│   └── axc.py          # CLI entry point
├── examples/
│   ├── safety_guard.ax # Basic limit constraint (should PASS)
│   ├── paradox.ax      # Contradiction (should FAIL)
│   ├── always_safe.ax  # Inductive invariant proof (should PASS)
│   ├── paradox_test.ax # Inductive step failure (should FAIL)
│   ├── bmc_test.ax     # Liveness: eventually() (should PASS)
│   ├── channels_test.ax# Two-system channel (should PASS)
│   ├── deadlock_test.ax# Missing recv → deadlock (should FAIL)
│   └── ghost_heap.ax   # Linear memory auto-freed (should PASS)
├── tests/
│   └── run_all.py      # End-to-end test runner
├── docs/
│   ├── PRD.md          # Product Requirements Document
│   └── Design.md       # Architecture Design Document
├── host.c              # Windows thread host for compiled systems
├── build.ps1           # Full pipeline build script
├── task.md             # Master task list
└── IMPLEMENTATION_PLAN.md
```

---

## The Axiom Language (.ax)

### Basic constraint verification
```axiom
val core_temp: Int
assert core_temp = 95
limit core_temp < 100      // compiler proves this at compile-time
```

### Temporal invariants (induction proof)
```axiom
system SafetyCounter {
    val count = 0
    rule step {
        next(count) = count + 1
    }
    always(count >= 0)     // proven by k-induction
}
```

### Liveness properties (BMC)
```axiom
system Progress {
    val x = 0
    rule step {
        next(x) = x + 1
    }
    eventually(x >= 10)    // proven by bounded model checking
}
```

### Concurrent systems with channels
```axiom
channel PingPong : Float

system Ping {
    val x = 0.0
    rule step {
        next(x) = x + 1.0
        send(PingPong, x)
    }
    always(x >= 0.0)
}

system Pong {
    val received_val = 0.0
    rule step {
        recv(PingPong, received_val)
    }
    always(received_val >= 0.0)
}
```

### Linear memory (Ghost Heap)
```axiom
system GhostPing {
    rule step {
        val p: *Float = new(42.0)
        // Compiler ghost-injects: free(p)
        // Zero leaks, zero runtime GC
    }
}
```

---

## Pipeline Architecture

```
.ax source
    │
    ▼ [Stage 1] Cognitive Frontend (compiler.py)
  Abstract Logic Tree (ALT)
    │
    ▼ [Stage 2] Logical Middle-End (solver.py)
  Linear Semantic Pass → Z3 SMT Verification
  · Deadlock check (BMC)
  · Invariant proof (k-induction)
  · Liveness proof (BMC)
    │
    ▼ [Stage 3] Physical Backend (backend.py)  --emit-llvm
  LLVM IR (.ll) + Object file (.obj)
    │
    ▼ [Stage 4] Linker (gcc/clang + host.c)   build.ps1
  axiom_run.exe
```

---

## 📚 Documentation

- **[Demo Guide](examples/demo/README.md)** - Complete walkthrough with examples
- **[Security Guide](SECURITY.md)** - Best practices for credential management
- **[Implementation Plan](IMPLEMENTATION_PLAN.md)** - Development roadmap
- **[Product Requirements](docs/PRD.md)** - Full specification
- **[Architecture Design](docs/Design.md)** - Technical design document

## 🤝 Contributing

We welcome contributions! Areas of interest:
- Additional verified components
- Parser extensions
- Performance optimizations
- Documentation and tutorials
- Test cases

## 📄 License

MIT License - See LICENSE file for details

---

## 🎊 The Vision

**Axiom's mission is to eliminate software bugs through mathematical certainty.**

We believe that:
- Safety should be **PROVEN**, not tested
- Correctness should be **ENFORCED**, not hoped for
- Verification should be **AUTOMATIC**, not manual

**The age of "testing and hoping" is OVER.**

**The age of "proving and knowing" has BEGUN.**

---

<p align="center">
  <sub>Built with 🔒 by the Axiom Team</sub><br>
  <sub>"Proving and Knowing" - The Future of Software Engineering</sub>
</p>

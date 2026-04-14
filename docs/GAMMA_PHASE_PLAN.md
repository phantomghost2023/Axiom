# Gamma Phase: From Prototype to Platform

**Started:** April 14, 2026  
**Status:** 📋 **Planning** - Awaiting approval

---

## 🎯 Vision

Transform Axiom from a **Python-based research prototype** into a **production-grade systems language** with:

1. **100x faster compilation** (Rust-based compiler)
2. **Verified standard library** (proven-safe core utilities)
3. **Bare-metal targets** (ARM/RISC-V without OS)
4. **Self-hosting capability** (Axiom compiles itself)

---

## 📐 Architecture

### Phase 1: Rust-Based Compiler (Gamma-1)

**Goal**: Rewrite frontend + solver-bridge in Rust

**Why Rust?**
- ✅ Excellent LLVM bindings (Inkwell crate)
- ✅ Zero-cost abstractions (matches Axiom philosophy)
- ✅ Memory safety without GC
- ✅ Professional-grade ecosystem
- ✅ Foundation for self-hosting later

**AST Translation Map** (Python → Rust):

```rust
// Python AST
@dataclass
class Declaration(Statement):
    name: str
    type: str
    initial_value: Optional[Expr] = None
    array_size: Optional[Expr] = None

// Rust AST
#[derive(Debug, Clone)]
pub enum Declaration {
    Declaration {
        name: String,
        type_: Type,
        initial_value: Option<Box<Expr>>,
        array_size: Option<Box<Expr>>,
    }
}

#[derive(Debug, Clone)]
pub enum Type {
    Int,
    Float,
    Pointer(Box<Type>),  // *Float, *Byte
    Array(Box<Type>, Box<Expr>),  // *Float[64]
}
```

**Implementation Order**:
1. **Lexer** (Lark → logos/pest) - 1 week
2. **Parser** (Lark grammar → Rust parser) - 2 weeks
3. **AST** (Python dataclasses → Rust enums) - 1 week
4. **Solver Bridge** (Z3 Python API → z3 crate) - 2 weeks
5. **Backend** (llvmlite → Inkwell) - 2 weeks
6. **Integration Tests** - 1 week

**Total Estimate**: 9 weeks

---

### Phase 2: Verified Standard Library (Gamma-2)

**Goal**: Core libraries written in Axiom, proven safe, exported as C binaries

**Components**:
1. **Collections**:
   ```axiom
   // Verified dynamic array
   system Vector[T] {
       global val capacity: Int = 16
       val buffer: *T[capacity] = new(zero)
       val size: Int = 0
       
       rule push(element: T) {
           always(size < capacity)  // Proven safe
           next(buffer[size]) = element
           next(size) = size + 1
       }
   }
   ```

2. **Concurrency Primitives**:
   ```axiom
   // Verified channel
   system Channel[T] {
       global val state: Int = 0  // 0=empty, 1=ready
       val buffer: *T[1] = new(zero)
       
       rule send(value: T) {
           always(state == 0)  // Proven no double-send
           next(buffer[0]) = value
           next(state) = 1
       }
   }
   ```

3. **Math Utilities**:
   - Verified sorting algorithms
   - Proven-correct search
   - Bounds-checked string operations

**Export Strategy**:
- Compile to `.obj` files with C ABI
- Generate header files automatically
- Link with C/C++/Rust projects

---

### Phase 3: Hardware Targets (Gamma-3)

**Goal**: Compile Axiom directly for bare-metal ARM/RISC-V

**Targets**:
1. **ARM Cortex-M** (microcontrollers)
   - No OS required
   - Direct hardware access
   - Real-time guarantees

2. **RISC-V** (open-source ISA)
   - Custom extensions for Axiom semantics
   - Formal verification of ISA mapping

3. **x86_64 Bare-Metal**
   - Bootloader integration
   - Direct hardware interrupts

**Implementation**:
- Custom LLVM target configurations
- Hardware-specific runtime (minimal)
- Verified interrupt handlers

---

### Phase 4: Self-Hosting (Gamma-4)

**Goal**: Axiom compiler written in Axiom itself

**Strategy**:
1. **Bootstrap**: Rust compiler compiles Axiom subset
2. **Iterate**: Axiom subset compiles larger Axiom subset
3. **Complete**: Full Axiom compiler written in Axiom

**Proof**:
- Compiler's own memory safety proven by Axiom
- Eliminates "trusted computing base" concern
- Ultimate demonstration of language capabilities

**Design Challenge**:
- How to express compiler phases in Axiom?
- Can Z3 verify compiler correctness?
- Performance vs. verification trade-offs

---

## 🚀 Implementation Priority

### Option A: Rust First (Recommended)

**Pros**:
- ✅ Immediate 100x speedup
- ✅ Professional-grade tooling
- ✅ Better LLVM integration
- ✅ Attracts systems programmers
- ✅ Foundation for self-hosting

**Cons**:
- ❌ Requires learning Rust (if not already known)
- ❌ Larger codebase to maintain
- ❌ Delays self-hosting by 6-9 months

**Timeline**:
- Month 1-2: Lexer + Parser
- Month 3-4: AST + Solver Bridge
- Month 5-6: Backend + Integration
- Month 7-9: Optimization + Release

---

### Option B: Self-Host First (Ambitious)

**Pros**:
- ✅ Ultimate "flex" - proves language maturity
- ✅ No Rust dependency
- ✅ Immediate self-verification

**Cons**:
- ❌ Python performance bottleneck remains
- ❌ Compiler development in unproven language
- ❌ High risk of failure
- ❌ Delays production readiness

**Timeline**:
- Month 1-3: Design Axiom subset for compiler
- Month 4-6: Implement lexer + parser in Axiom
- Month 7-9: Implement solver bridge (Z3 FFI)
- Month 10-12: Bootstrap complete compiler

---

## 📊 Success Metrics

### Gamma-1 (Rust Compiler)
- [ ] Compilation speed: <100ms for 1000-line program
- [ ] Memory usage: <50MB during compilation
- [ ] Test coverage: 100% of Python feature set
- [ ] Zero regressions from Python version

### Gamma-2 (Verified Std)
- [ ] 10+ core data structures
- [ ] All operations proven safe
- [ ] C ABI compatibility
- [ ] Documentation + examples

### Gamma-3 (Hardware Targets)
- [ ] ARM Cortex-M support
- [ ] RISC-V support
- [ ] Bare-metal boot sequence
- [ ] Hardware interrupt handling

### Gamma-4 (Self-Hosting)
- [ ] Axiom compiler written in Axiom
- [ ] Compiler verifies its own safety
- [ ] Bootstraps from Rust version
- [ ] Can compile itself

---

## 💡 Design Challenges

### Challenge 1: Z3 Integration in Rust

**Problem**: Z3 Rust bindings are less mature than Python API

**Solution**:
- Use `z3` crate (official bindings)
- Fallback to FFI if needed
- Cache solver results for performance

### Challenge 2: LLVM IR Generation

**Problem**: Inkwell has different API than llvmlite

**Solution**:
- Abstract backend behind trait
- Implement for both llvmlite (Python) and Inkwell (Rust)
- Shared test suite ensures parity

### Challenge 3: Self-Hosting Complexity

**Problem**: Compiler needs features it doesn't have yet

**Solution**:
- Start with minimal subset (lexer + parser only)
- Gradually add features (chicken-and-egg problem)
- Use Rust compiler as bootstrap

---

## 🎯 Recommendation

**Vote for Option A: Rust-Based Compiler**

**Rationale**:
1. Axiom has proven its **concept** (Beta-1 through Beta-5)
2. Now needs to prove its **viability** (performance, portability)
3. Rust provides **professional foundation** for self-hosting later
4. **Faster time-to-production** (9 months vs 12+ months)
5. **Lower risk** (mature ecosystem, proven LLVM integration)

**Self-hosting remains the ultimate goal**, but Rust first ensures Axiom becomes a real platform, not just a research project.

---

## 📝 Next Steps

1. **Approve Gamma Phase direction** (Rust vs Self-Host first)
2. **Set up Rust project structure** (Cargo.toml, modules)
3. **Implement lexer in Rust** (logos or pest crate)
4. **Migrate grammar** (Lark → Rust parser)
5. **Run impossible_test.ax** through new compiler (parity check)

---

**Beta-5 is complete.** The Python prototype has reached its zenith. It's time to build the platform.

**Gamma Phase awaits.**

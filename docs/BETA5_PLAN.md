# Beta-5: The Synchronous Fabric (Global Invariants)

**Status:** 🚧 **Phase 1 Complete** - Grammar + AST implemented, solver integration in progress  
**Started:** April 13, 2026

---

## 🎯 Goal

Enable **global shared state** that multiple systems can observe and update atomically, with Z3 proving the absence of race conditions.

---

## ✅ Phase 1: Grammar + AST (Complete)

### Implementation

**Grammar** (`compiler.py`):
```lark
start: (system | channel_decl | extern_decl | global_decl | stmt)*
global_decl: "global" decl  -> global_declaration
```

**AST Node**:
```python
@dataclass
class GlobalDecl(Statement):
    """Beta-5: Global shared variable accessible by all systems"""
    declaration: Declaration
```

**Transformer**:
- GlobalDecl stays at top-level (not wrapped in `__global__`)
- Passed through to solver for processing

### Test Case Created
- `examples/global_invariant.ax` - Demonstrates global variables with atomic transitions

### Current Status
✅ Grammar parses successfully  
✅ AST nodes created  
✅ Transformer processes GlobalDecl  
⏳ Solver initialization (partial - needs completion)

---

## ⏳ Phase 2: Solver Integration (In Progress)

### What's Done
- GlobalDecl registered in `var_types` with `"__global__"` system name
- Array size tracking for global arrays (if applicable)

### What Remains

#### 1. Global Variable Initialization
```python
# In _build_init_state():
for global_decl in global_decls:
    decl = global_decl.declaration
    v0 = self._get_var("__global__", decl.name, 0, decl.type)
    init.append(v0 == self._lower_expr(decl.initial_value, "__global__", 0))
```

#### 2. Atomic Transition Proof
Track which systems propose `next(global_var)` updates:
```python
global_proposals: Dict[str, List[str]] = {}  # global_var -> [systems proposing update]

for sys in systems:
    for rule in sys.rules:
        for stmt in rule.body:
            if proposes_global_update(stmt):
                global_proposals[stmt.target].append(sys.name)

# Generate Z3 constraint:
for global_var, proposing_systems in global_proposals.items():
    if len(proposing_systems) > 1:
        # Mutual exclusion constraint
        for i in range(len(proposing_systems)):
            for j in range(i+1, len(proposing_systems)):
                sys_a = proposing_systems[i]
                sys_b = proposing_systems[j]
                solver.add(¬(sys_a_updates ∧ sys_b_updates))
```

**Violation Output**:
```
[VERIFICATION ERROR: Non-Deterministic Global Update]
  Global variable 'shared_counter' is updated by multiple systems:
    - CounterA (line 15)
    - ObserverB (line 28)
  This creates a race condition at runtime.
```

#### 3. Cross-System Variable References (Future)
Support `SystemA.var` syntax in expressions for cross-system invariants.

---

## 📋 Phase 3: Backend Code Generation (Planned)

### Atomic Operations
```llvm
; Global variable as std::atomic<Int>
@shared_counter = global i64 0, align 8

; Atomic update (cmpxchg)
define void @CounterA_step() {
  %old = load atomic i64, i64* @shared_counter
  %new = add i64 %old, 1
  %success = cmpxchg i64* @shared_counter, i64 %old, i64 %new
  br i1 %success, label %done, label %retry
}
```

### Backend Mapping
- Globals → `std::atomic<T>` in LLVM IR
- Reads → `load atomic`
- Writes → `cmpxchg` loop (compare-and-exchange)
- No mutex locks needed (hardware atomic operations)

---

## 🧪 Test Plan

### Test 1: Single Updater (Should Pass)
```axiom
global val counter: Int = 0

system Updater {
    rule step {
        next(counter) = counter + 1
    }
}

system Reader {
    rule step {
        val x = counter  // Read-only access
    }
}

always(counter >= 0)
```
**Expected**: ✅ PASS - Only one system updates

### Test 2: Multiple Updaters (Should Fail)
```axiom
global val counter: Int = 0

system A {
    rule step {
        next(counter) = counter + 1
    }
}

system B {
    rule step {
        next(counter) = counter + 2  // CONFLICT!
    }
}
```
**Expected**: ❌ FAIL - Non-deterministic global update

### Test 3: Global Invariant (Should Pass)
```axiom
global val total: Int = 0

system Producer {
    rule step {
        next(total) = total + 1
    }
}

always(total >= 0)
```
**Expected**: ✅ PASS - Invariant holds

---

## 🔗 Dependencies

- ✅ Beta-4: Verified Collections (complete)
- ⏳ Beta-5 Phase 1: Grammar + AST (complete)
- ⏳ Beta-5 Phase 2: Solver integration (in progress)
- 📋 Beta-5 Phase 3: Backend generation (planned)

---

## 📝 Design Decisions

### Option B: Atomic Transitions (Chosen)

**Rationale**:
- Aligns with Axiom's timestep semantics
- Maps to hardware `cmpxchg` instruction
- Z3 can prove mutual exclusion at compile-time
- No runtime mutex overhead

**Alternative Considered**:
- Option A: Immutable Globals (too restrictive)
- Option C: Mutex Locks (runtime overhead, not provable)

### Z3 Representation: Time-Indexed Variables

Globals are represented as `Global.var_t` and `Global.var_{t+1}`, shared by all systems in the transition relation.

**Advantages**:
- Clean integration with existing timestep model
- Cross-system invariants reference globals directly
- Solver proves properties across all systems simultaneously

---

## 🚀 Next Steps

1. **Complete Phase 2**:
   - Finish global variable initialization in `_build_init_state()`
   - Implement atomic transition proof
   - Create test cases for conflict detection

2. **Phase 3**:
   - Generate atomic LLVM IR for globals
   - Implement `cmpxchg` loop for updates
   - Test with multi-threaded execution

3. **Integration**:
   - Combine with Beta-4 arrays for global array buffers
   - Cross-system channel + global state patterns
   - Real-world orchestration scenarios

---

**Beta-5 Phase 1 is complete.** The grammar and AST foundation is solid. Phase 2 (solver integration) is the critical path to completion.

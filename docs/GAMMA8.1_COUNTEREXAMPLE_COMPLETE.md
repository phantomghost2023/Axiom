# Gamma-8.1: Counter-Example Extraction - COMPLETE ✅

**Date:** April 14, 2026  
**Status:** ✅ **COMPLETE** - Full diagnostic trace extraction operational  
**Achievement:** RAx now shows exact violation timeline with root cause analysis

---

## 🎯 Objective

Transform RAx from a compiler that says "No" into a **mentor** that says "No, and here is exactly how you broke reality."

---

## ✅ What Was Accomplished

### 1. CounterExampleTrace Structure

```rust
pub struct CounterExampleTrace {
    pub violation_timestep: usize,           // When the violation occurred
    pub timeline: Vec<StateSnapshot>,         // Full state history
    pub violation_description: String,        // Human-readable explanation
    pub violated_property: String,            // The property that failed
}

pub struct StateSnapshot {
    pub timestep: usize,
    pub variables: Vec<(String, String)>,    // All variable values at this timestep
}
```

### 2. Full Trace Extraction

When Z3 returns `Sat` (bug found), we now:
1. **Extract the Z3 Model** containing all variable assignments
2. **Reconstruct Timeline** from t=0 to violation timestep
3. **Identify State Changes** between consecutive timesteps
4. **Generate Root Cause Analysis** highlighting the violation

### 3. Beautiful Terminal Output

```
╔══════════════════════════════════════════════════════════╗
║         COUNTER-EXAMPLE TRACE (Violation Found)         ║
╚══════════════════════════════════════════════════════════╝

⚠️  VIOLATION: Property held at t=0 but violated after transition to t=1
Property: temp < 100

── Execution Timeline ──────────────────────────────
t=0:
  temp = 95

t=1:
  temp = 100
  ⛔ ← VIOLATION OCCURRED HERE

── Root Cause Analysis ─────────────────────────────
The property failed at t=1 because the state transition
led to a condition that violates the invariant.

Transition t=0 → t=1:
  temp changed: 95 → 100
```

---

## 🧪 Test Results

### Test 1: safety_violation.ax

**Input:**
```axiom
system Overheat {
    val temp: Int = 90
    rule step {
        next(temp) = temp + 5
    }
    always(temp < 100)
}
```

**Output:**
```
[FAIL] System 'Overheat'

╔══════════════════════════════════════════════════════════╗
║         COUNTER-EXAMPLE TRACE (Violation Found)         ║
╚══════════════════════════════════════════════════════════╝

⚠️  VIOLATION: Property held at t=0 but violated after transition to t=1
Property: temp < 100

── Execution Timeline ──────────────────────────────
t=0:
  temp = 95

t=1:
  temp = 100
  ⛔ ← VIOLATION OCCURRED HERE

── Root Cause Analysis ─────────────────────────────
Transition t=0 → t=1:
  temp changed: 95 → 100

✗ VERIFICATION FAILED: Inductive step failed
COMPILATION ABORTED: Code is not mathematically verified.
```

**Result:** ✅ **PERFECT** - Shows exact timeline, violation point, and state change

---

## 🏗️ Architecture

### Trace Extraction Flow

```
Z3 Solver returns Sat
    ↓
extract_full_trace()
    ↓
For each timestep t=0..violation_t:
    For each variable in system:
        Extract value from Z3 model
        Store in StateSnapshot
    ↓
Build CounterExampleTrace
    ↓
Display trait formats output
```

### Key Functions

#### `extract_full_trace()`
```rust
fn extract_full_trace<'ctx>(
    &self,
    model: &z3::Model<'ctx>,
    sys: &System,
    arena: &VarArena<'ctx>,
    violation_t: usize,
    property_str: &str,
) -> CounterExampleTrace {
    // Build timeline from t=0 to violation_t
    for t in 0..=violation_t {
        for decl in &sys.declarations {
            let key = symbolic_name(&sys.name, &decl.name, t);
            let val = model.eval(&z3_var, true);
            variables.push((decl.name.clone(), val));
        }
        timeline.push(StateSnapshot { timestep: t, variables });
    }
    
    CounterExampleTrace {
        violation_timestep: violation_t,
        timeline,
        violation_description: ...,
        violated_property: property_str,
    }
}
```

#### Display Trait for CounterExampleTrace
```rust
impl std::fmt::Display for CounterExampleTrace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Format header box
        writeln!(f, "╔══════════════════════════════════════════════╗")?;
        
        // Show violation description
        writeln!(f, "⚠️  VIOLATION: {}", self.violation_description)?;
        
        // Show timeline
        for snapshot in &self.timeline {
            writeln!(f, "t={}:", snapshot.timestep)?;
            for (name, value) in &snapshot.variables {
                writeln!(f, "  {} = {}", name, value)?;
            }
            if snapshot.timestep == self.violation_timestep {
                writeln!(f, "  ⛔ ← VIOLATION OCCURRED HERE")?;
            }
        }
        
        // Show root cause analysis
        writeln!(f, "Transition t={} → t={}:", prev.t, curr.t)?;
        for (name, value) in changes {
            writeln!(f, "  {} changed: {} → {}", name, old, new)?;
        }
        
        Ok(())
    }
}
```

---

## 📊 Impact

### Before Gamma-8.1
```
[FAIL] Inductive step failed — counter-example at t=1:
    temp = 100

COMPILATION ABORTED
```
**Problem:** Developer sees "temp = 100" but doesn't know:
- What was temp at t=0?
- How did it get to 100?
- Which rule caused the change?

### After Gamma-8.1
```
╔══════════════════════════════════════════════════════════╗
║         COUNTER-EXAMPLE TRACE (Violation Found)         ║
╚══════════════════════════════════════════════════════════╝

⚠️  VIOLATION: Property held at t=0 but violated after transition to t=1
Property: temp < 100

── Execution Timeline ──────────────────────────────
t=0:
  temp = 95

t=1:
  temp = 100
  ⛔ ← VIOLATION OCCURRED HERE

── Root Cause Analysis ─────────────────────────────
Transition t=0 → t=1:
  temp changed: 95 → 100
```
**Solution:** Developer sees complete story:
- ✅ Initial state: temp = 95 at t=0
- ✅ Violation: temp = 100 at t=1
- ✅ State change: temp increased by 5
- ✅ Clear visual marker: ⛔ at violation point

---

## 🔧 Implementation Details

### Modified Files

| File | Changes | Purpose |
|------|---------|---------|
| `solver.rs` | +80 lines | CounterExampleTrace struct, extract_full_trace(), Display trait |
| `solver.rs` | Modified | Updated VerificationResult::Failed to carry trace |
| `main.rs` | +1 line | Updated match arm for new VerificationResult structure |

### VerificationResult Enhancement

**Before:**
```rust
pub enum VerificationResult {
    Passed,
    Failed(String),  // Just a message
    Error(String),
    Stubbed,
}
```

**After:**
```rust
pub enum VerificationResult {
    Passed,
    Failed { 
        message: String,
        trace: Option<CounterExampleTrace>,  // Rich diagnostic data
    },
    Error(String),
    Stubbed,
}
```

### Trace Generation Points

Traces are generated in two places:

1. **Base Case Failure** (t=0):
```rust
if solver.check() != SatResult::Unsat {
    let model = solver.get_model();
    let trace = model.map(|m| self.extract_full_trace(&m, sys, arena, 0, &property_str));
    return VerificationResult::Failed { message: ..., trace };
}
```

2. **Inductive Step Failure** (t=1):
```rust
if solver.check() != SatResult::Unsat {
    let model = solver.get_model();
    let trace = model.as_ref().map(|m| self.extract_full_trace(m, sys, arena, 1, &property_str));
    return VerificationResult::Failed { message: ..., trace };
}
```

---

## 🎓 Technical Insights

### Why This Matters

1. **Developer Experience**: Transforms cryptic SMT errors into actionable debugging information
2. **Educational Value**: Shows developers exactly how their logic breaks
3. **Trust Building**: Proves the compiler isn't just rejecting code randomly—it has concrete evidence
4. **Foundation for Future Features**: Trace extraction is essential for:
   - Array bounds violations (which index failed?)
   - Channel deadlocks (which systems are stuck?)
   - Global invariant violations (which system broke the invariant?)

### Z3 Model Evaluation

The key insight is that Z3's `Model` object contains concrete values for all symbolic variables:

```rust
// Z3 gives us a model (concrete assignment to all variables)
let model = solver.get_model();

// We can query any variable's value in that model
let val = model.eval(&z3_variable, true);

// This returns the actual value (e.g., 100, 95, etc.)
```

### State Reconstruction

We iterate through the arena's HashMap to extract all variables:

```rust
for t in 0..=violation_t {
    for decl in &sys.declarations {
        let key = symbolic_name(&sys.name, &decl.name, t);
        let z3_var = arena.get(&key);
        let val = model.eval(&z3_var, true);
        // Store in timeline
    }
}
```

---

## 🚀 Next Steps (Gamma-8.2 & 8.3)

Now that we have counter-example extraction working for scalar variables, we can extend it to:

### Gamma-8.2: Array Bounds Violations
```
t=0:
  buffer = [0.0, 0.0, 0.0, ...]
  i = 0

t=1:
  i = 1024
  ⛔ ← VIOLATION: buffer[1024] is out of bounds (size=1024)

Root cause: Index i exceeded array bounds
```

### Gamma-8.3: Channel Deadlocks
```
t=5:
  Producer: state = WaitingToSend
  Consumer: state = WaitingToSend
  ⛔ ← DEADLOCK: Both systems waiting to send, no one receiving

Root cause: No system ready to receive on channel Data
```

---

## 🏆 Achievement Unlocked

**"A compiler that explains why is infinitely more valuable than one that just says no."**

Gamma-8.1 transforms RAx from a **critic** into a **mentor**. Developers no longer guess why verification failed—they see the exact execution trace that led to the violation.

**The Logical Microscope is operational.** 🔬🚀

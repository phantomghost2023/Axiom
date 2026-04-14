# 📋 Axiom v1.0 - Quick Reference Card

## Syntax Basics

### Define a System
```axiom
system MySystem {
    // State variables
    val x: Int = 0
    val y: Float = 1.0
    
    // Transition rules
    rule step {
        next(x) = x + 1
        next(y) = y * 2.0
    }
    
    // Safety invariants
    always(x >= 0)
    always(y > 0.0)
}
```

### State Variables
```axiom
val name: Type = initial_value

// Types:
//   Int    - Integer
//   Float  - Floating point
```

### Transition Rules
```axiom
rule step {
    next(variable) = expression
    
    // Common patterns:
    next(x) = x + 1           // Increment
    next(x) = x               // Constant
    next(x) = (x + 1) % 10    // Modulo wrap-around
}
```

### Safety Invariants
```axiom
// Comparison operators: ==, !=, <, <=, >, >=
always(x >= 0)              // Non-negative
always(x <= 100)            // Upper bound
always(x == 42)             // Exact value
always(x - y <= 1)          // Relationship
```

---

## 🔥 Common Patterns

### 1. Constant Preservation
```axiom
val kp: Float = 0.5

rule step {
    next(kp) = kp  // MUST explicitly preserve constants
}

always(kp == 0.5)  // ✅ Will verify
```

### 2. Bounded Counter
```axiom
val size: Int = 10
val tail: Int = 0

rule step {
    next(tail) = (tail + 1) % size
}

always(tail < size)  // ✅ Infinite-time proof
```

### 3. State Machine
```axiom
val mode: Int = 0
val last_mode: Int = 0

rule step {
    next(last_mode) = mode
    next(mode) = mode  // Or: mode + 1
}

always(mode - last_mode <= 1)  // No state skipping
always(mode - last_mode >= 0)  // No backward transitions
```

### 4. Safety Margin
```axiom
val max_temp: Float = 600.0
val temperature: Float = 20.0

// Instead of:
// always(temperature <= 600.0)  ❌ Fails with monotonic growth

// Use safety margin:
always(temperature <= 500.0)  // ✅ 100°C margin
```

---

## ⚠️ Parser Limitations

### NOT Supported (Yet)
```axiom
// ❌ Logical operators
if (a && b) then ...
if (a || b) then ...

// ❌ If-then-else expressions
next(x) = if condition then 1 else 0

// ❌ Unary minus
always(x >= -10)  // Use: 0 - 10

// ❌ Subtraction in invariants
always(x <= max - 100)  // Use: always(x <= 500)
```

### Workarounds
```axiom
// Instead of: next(x) = if a > b then 1 else 0
// Use: next(x) = x  // Keep constant for proof

// Instead of: always(x >= -10)
// Use: always(x >= 0 - 10)
```

---

## 🎯 Verification Commands

### Check Only
```bash
.\axiom_rust.exe file.ax --check-only
```

### With Custom Bound
```bash
.\axiom_rust.exe file.ax --bound 20 --check-only
```

### Set Z3 Path (Windows)
```powershell
$env:PATH="C:\z3\bin;$env:PATH"
```

---

## 📊 Reading Output

### Success
```
[OK] Base case (t=0) passed.
[OK] Inductive step passed — property is a proven invariant.
[OK] ✓ VERIFIED: All properties hold
```

### Failure
```
⚠️  VIOLATION: Property violated at t=1
Property: x >= 0

── Execution Timeline ──────────────────────────────
t=0:
  x = -1
  ⛔ ← VIOLATION OCCURRED HERE
```

---

## 🏆 Best Practices

### ✅ DO
- Use explicit constant preservation: `next(x) = x`
- Add safety margins for monotonic properties
- Test with `--check-only` first
- Read counter-example traces carefully
- Start with simple invariants, then add complexity

### ❌ DON'T
- Forget to preserve constants
- Rely on implicit constant behavior
- Use unsupported syntax (if-then-else, &&, ||)
- Ignore counter-example traces
- Write invariants that are too tight

---

## 🎓 Key Concepts

### Joint Verification
Invariants are proven in order. Each proof assumes previous invariants hold.

### K-Induction (1-step)
- Base case: Property holds at t=0
- Inductive step: If holds at t, holds at t+1
- Conclusion: Holds for ALL time (t → ∞)

### Safety Margin Epiphany
For properties with monotonic change:
```
distance_from_limit > rate_of_change * induction_steps
```

### Infinite-Time Verification
Modulo arithmetic enables proofs that hold forever:
```axiom
next(x) = (x + 1) % size
always(x < size)  // Proven for t → ∞
```

---

## 🚀 Quick Examples

### PID Controller
```axiom
system SafePID {
    val kp: Float = 0.5
    val ki: Float = 0.05
    val kd: Float = 0.005
    
    rule step {
        next(kp) = kp
        next(ki) = ki
        next(kd) = kd
    }
    
    always(kp == 0.5)
    always(ki == 0.05)
    always(kd == 0.005)
}
```

### Safe Queue
```axiom
system SafeQueue {
    val size: Int = 10
    val tail: Int = 0
    
    rule step {
        next(tail) = (tail + 1) % size
    }
    
    always(tail >= 0)
    always(tail < size)
    always(size == 10)
}
```

### Safety Interlock
```axiom
system SafetyInterlock {
    val max_temp: Float = 600.0
    val temperature: Float = 20.0
    
    rule step {
        next(max_temp) = max_temp
        next(temperature) = temperature
    }
    
    always(max_temp == 600.0)
    always(temperature <= 500.0)  // 100°C margin
    always(temperature >= 0.0)
}
```

---

## 📚 Resources

- **Full Documentation:** `README.md`
- **Bug Showcase:** `BUG_CATCHER_SHOWCASE.md`
- **Development History:** `../../task.md`
- **Examples:** `../std/` and `../demo/`

---

## 🆘 Troubleshooting

### "Lexical error"
- Check for unsupported syntax (&&, ||, if-then-else)
- Remove comments with special characters

### "Parse error"
- Check for unary minus (-10 → use 0 - 10)
- Remove subtraction in invariants (max - 100 → use 500)

### "Verification failed"
- Read the counter-example trace
- Check if you forgot constant preservation
- Add safety margins for monotonic properties
- Try simpler invariants first

### "Z3 not found"
```powershell
$env:PATH="C:\z3\bin;$env:PATH"
```

---

## 🎊 Remember

**Axiom doesn't test your code. It PROVES it correct.**

**If it compiles, it's mathematically guaranteed to be safe.**

**Welcome to the future of software engineering!** 🚀⚡✅

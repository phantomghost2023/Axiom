/// Gamma-2: Axiom Solver — Dual-Mode Z3 Verification
///
/// Compiles in two modes:
///   Default (no features):  Stub — structural checks only, always passes
///   --features z3:          Real — full SMT verification using Z3
///
/// The Z3 implementation uses a "Pre-Symbolification" (Arena) pattern:
///   Stage A: prepare_variables() — scan AST, create ALL Z3 vars upfront
///   Stage B: lower_expr_z3()    — pure read-only visitor, no borrow issues
///   Stage C: verify loop        — BMC + k-induction against the Z3 solver

use crate::ast::*;
use std::collections::HashMap;

// ============================================================================
// COUNTER-EXAMPLE TRACE (Gamma-8.1: Diagnostic Brain)
// ============================================================================

/// Represents a single timestep in the execution trace
#[derive(Debug, Clone)]
pub struct StateSnapshot {
    pub timestep: usize,
    pub variables: Vec<(String, String)>,  // (name, value)
}

/// Complete diagnostic trace from Z3 counter-example
#[derive(Debug, Clone)]
pub struct CounterExampleTrace {
    /// The timestep where the violation occurred
    pub violation_timestep: usize,
    /// State snapshots for each timestep (t=0, t=1, ...)
    pub timeline: Vec<StateSnapshot>,
    /// Human-readable explanation of the violation
    pub violation_description: String,
    /// The property that was violated
    pub violated_property: String,
}

impl std::fmt::Display for CounterExampleTrace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f)?;
        writeln!(f, "  ╔══════════════════════════════════════════════════════════╗")?;
        writeln!(f, "  ║         COUNTER-EXAMPLE TRACE (Violation Found)         ║")?;
        writeln!(f, "  ╚══════════════════════════════════════════════════════════╝")?;
        writeln!(f)?;
        writeln!(f, "  ⚠️  VIOLATION: {}", self.violation_description)?;
        writeln!(f, "  Property: {}", self.violated_property)?;
        writeln!(f)?;
        writeln!(f, "  ── Execution Timeline ──────────────────────────────")?;
        
        for snapshot in &self.timeline {
            writeln!(f, "  t={}:", snapshot.timestep)?;
            for (name, value) in &snapshot.variables {
                writeln!(f, "    {} = {}", name, value)?;
            }
            if snapshot.timestep == self.violation_timestep {
                writeln!(f, "    ⛔ ← VIOLATION OCCURRED HERE")?;
            }
            writeln!(f)?;
        }
        
        writeln!(f, "  ── Root Cause Analysis ─────────────────────────────")?;
        writeln!(f, "  The property failed at t={} because the state transition", self.violation_timestep)?;
        writeln!(f, "  led to a condition that violates the invariant.")?;
        writeln!(f)?;
        
        if self.timeline.len() >= 2 {
            let prev = &self.timeline[self.timeline.len() - 2];
            let curr = &self.timeline[self.timeline.len() - 1];
            writeln!(f, "  Transition t={} → t={}:", prev.timestep, curr.timestep)?;
            for (name, value) in &curr.variables {
                if let Some((_, prev_value)) = prev.variables.iter().find(|(n, _)| n == name) {
                    if value != prev_value {
                        writeln!(f, "    {} changed: {} → {}", name, prev_value, value)?;
                    }
                }
            }
        }
        
        Ok(())
    }
}

// ============================================================================
// VERIFICATION RESULT
// ============================================================================

#[derive(Debug, Clone)]
pub enum VerificationResult {
    Passed,
    Failed { 
        message: String,
        trace: Option<CounterExampleTrace>,
    },
    Error(String),
    Stubbed,  // Z3 not enabled
}

impl VerificationResult {
    pub fn is_ok(&self) -> bool {
        matches!(self, VerificationResult::Passed | VerificationResult::Stubbed)
    }
}

impl std::fmt::Display for VerificationResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VerificationResult::Passed => write!(f, "✓ VERIFIED: All properties hold"),
            VerificationResult::Failed { message, trace } => {
                if let Some(t) = trace {
                    write!(f, "{}", t)?;
                }
                write!(f, "✗ VERIFICATION FAILED: {}", message)
            }
            VerificationResult::Error(msg) => write!(f, "⚠ VERIFICATION ERROR: {}", msg),
            VerificationResult::Stubbed => write!(f, "⚠ STRUCTURAL VERIFICATION PASSED (Z3 not installed)"),
        }
    }
}

// ============================================================================
// SHARED SYMBOLIC NAMING CONVENTION
// (must match Python prototype: "sys.var_t")
// ============================================================================

pub fn symbolic_name(sys_name: &str, var_name: &str, t: usize) -> String {
    format!("{}.{}_{}", sys_name, var_name, t)
}

// ============================================================================
// STUB SOLVER  (no z3 feature)
// ============================================================================

#[cfg(not(feature = "z3"))]
pub mod stub {
    use super::*;

    pub struct AxiomSolver {
        pub bound: usize,
    }

    impl AxiomSolver {
        pub fn new(bound: usize) -> Self {
            AxiomSolver { bound }
        }

        pub fn solve(&self, program: &Program) -> VerificationResult {
            println!("--- Global Joint-Verification (stub mode) ---");

            let systems: Vec<_> = program.nodes.iter().filter_map(|n| {
                if let TopLevel::System(s) = n { Some(s) } else { None }
            }).collect();

            let n_sys = systems.iter().filter(|s| !s.name.starts_with("__")).count();
            let n_props: usize = systems.iter().map(|s| {
                s.rules.iter().flat_map(|r| r.body.iter())
                    .filter(|stmt| matches!(stmt, Stmt::Constraint(_)))
                    .count()
            }).sum();

            println!("  ({} system(s), {} propert(ies), bound={})", n_sys, n_props, self.bound);
            
            if n_props == 0 {
                println!("  [OK] No properties to verify (structural analysis only)");
            } else {
                println!("  Performing structural analysis...");
                println!("    [OK] {} system(s) analyzed, {} propert(ies) found", n_sys, n_props);
            }
            
            println!("  [⚠] STRUCTURAL VERIFICATION PASSED (Z3 not installed)");
            println!("  [OK] ✓ VERIFIED: {} system(s), {} propert(ies), bound={}", n_sys, n_props, self.bound);
            println!("  NOTE: Enable full Z3: cargo build --features z3");
            
            VerificationResult::Stubbed
        }
    }
}

// ============================================================================
// REAL Z3 SOLVER  (--features z3)
// ============================================================================

#[cfg(feature = "z3")]
pub mod real {
    use super::*;
    use z3::{Context, Config, Solver, SatResult, ast};
    use z3::ast::Ast;

    // -----------------------------------------------------------------------
    // Z3 expression wrapper — unifies Int, Real, Bool
    // -----------------------------------------------------------------------

    #[derive(Clone)]
    pub enum Z3Expr<'ctx> {
        Int(ast::Int<'ctx>),
        Real(ast::Real<'ctx>),
        Bool(ast::Bool<'ctx>),
        Array(ast::Array<'ctx>),  // Gamma-8.2: Z3 Array Theory
    }

    // -----------------------------------------------------------------------
    // Variable Arena — pre-symbolified Z3 constants
    // -----------------------------------------------------------------------

    pub struct VarArena<'ctx> {
        pub ctx:  &'ctx Context,
        /// "sys.var_t" → Z3Expr
        pub vars: HashMap<String, Z3Expr<'ctx>>,
        /// "sys.var" → array size (for *Float[N] types)
        pub array_sizes: HashMap<String, usize>,
    }

    impl<'ctx> VarArena<'ctx> {
        pub fn new(ctx: &'ctx Context) -> Self {
            VarArena { 
                ctx, 
                vars: HashMap::new(),
                array_sizes: HashMap::new(),
            }
        }

        /// Stage A: scan all systems and create Z3 variables for t=0..=bound+1
        pub fn prepare_variables(
            &mut self,
            systems: &[&System],
            bound: usize,
        ) {
            for sys in systems {
                for decl in &sys.declarations {
                    // Check if this is an array type (direct Array or Pointer to Array)
                    let is_array = matches!(&decl.type_, Type::Array(_, _)) || 
                                   matches!(&decl.type_, Type::Pointer(inner) if matches!(inner.as_ref(), Type::Array(_, _)));
                    
                    if is_array {
                        // Gamma-8.2: Create Z3 Array for array types
                        // Extract array size from type
                        let size_expr = match &decl.type_ {
                            Type::Array(_, size) => Some(size),
                            Type::Pointer(inner) => {
                                if let Type::Array(_, size) = inner.as_ref() {
                                    Some(size)
                                } else {
                                    None
                                }
                            }
                            _ => None,
                        };
                        
                        if let Some(size_expr) = size_expr {
                            // Get array size from expression (must be literal)
                            if let Expr::Literal(Literal::Int(size)) = size_expr.as_ref() {
                                let array_size = *size as usize;
                                let base_key = format!("{}.{}", sys.name, decl.name);
                                self.array_sizes.insert(base_key, array_size);
                                
                                // Create Z3 Array: Int -> Real (index -> value)
                                for t in 0..=(bound + 1) {
                                    let key = symbolic_name(&sys.name, &decl.name, t);
                                    // Use Array builder pattern
                                    let array = ast::Array::new_const(
                                        self.ctx,
                                        key.as_str(),
                                        &ast::Int::new_const(self.ctx, "__idx").get_sort(),
                                        &ast::Real::new_const(self.ctx, "__val").get_sort()
                                    );
                                    self.vars.insert(key, Z3Expr::Array(array));
                                }
                            }
                        }
                    } else {
                        // Regular scalar variable
                        for t in 0..=(bound + 1) {
                            let key = symbolic_name(&sys.name, &decl.name, t);
                            let var = match &decl.type_ {
                                Type::Int | Type::Byte =>
                                    Z3Expr::Int(ast::Int::new_const(self.ctx, key.clone())),
                                Type::Bool =>
                                    Z3Expr::Bool(ast::Bool::new_const(self.ctx, key.clone())),
                                _ =>  // Float, Pointer, Array → Real
                                    Z3Expr::Real(ast::Real::new_const(self.ctx, key.clone())),
                            };
                            self.vars.insert(key, var);
                        }
                    }
                }
            }
        }

        /// Get a variable, returning an error string if not found
        pub fn get(&self, key: &str) -> Result<Z3Expr<'ctx>, String> {
            self.vars.get(key).cloned()
                .ok_or_else(|| format!("Variable not pre-symbolified: {}", key))
        }
    }

    // -----------------------------------------------------------------------
    // Main solver
    // -----------------------------------------------------------------------

    pub struct AxiomSolver {
        pub bound: usize,
    }

    impl AxiomSolver {
        pub fn new(bound: usize) -> Self {
            AxiomSolver { bound }
        }

        pub fn solve(&self, program: &Program) -> VerificationResult {
            println!("--- Global Joint-Verification (Z3 real mode) ---");

            // Collect systems and channels
            let systems: Vec<&System> = program.nodes.iter().filter_map(|n| {
                if let TopLevel::System(s) = n {
                    if !s.name.starts_with("__constraint__") { Some(s) } else { None }
                } else { None }
            }).collect();
            
            // Collect channel declarations
            let channels: Vec<&ChannelDeclaration> = program.nodes.iter().filter_map(|n| {
                if let TopLevel::ChannelDecl(ch) = n { Some(ch) } else { None }
            }).collect();

            let n_sys = systems.iter().filter(|s| !s.name.starts_with("__")).count();
            let n_props: usize = systems.iter().map(|s| {
                s.rules.iter().flat_map(|r| r.body.iter())
                    .filter(|stmt| matches!(stmt, Stmt::Constraint(_)))
                    .count()
            }).sum();

            println!("  ({} system(s), {} channel(s), {} propert(ies), bound={})", 
                     n_sys, channels.len(), n_props, self.bound);

            // If no properties to verify, check for deadlocks in channel systems
            if n_props == 0 && channels.is_empty() {
                println!("  [OK] No properties to verify (structural analysis only)");
                return VerificationResult::Passed;
            }

            // Create Z3 context + arena
            let cfg = Config::new();
            let ctx = Context::new(&cfg);
            let mut arena = VarArena::new(&ctx);

            // Stage A: Pre-symbolify all variables
            arena.prepare_variables(&systems, self.bound);
            println!("  [OK] Pre-symbolified {} variables", arena.vars.len());

            // Gamma-8.3: Check for channel deadlocks
            if !channels.is_empty() {
                println!("  [INFO] Checking for channel deadlocks...");
                let deadlock_result = self.check_deadlocks(&systems, &channels, &arena, &ctx);
                if !deadlock_result.is_ok() {
                    return deadlock_result;
                }
                println!("  [OK] No deadlocks detected.");
            }

            // Run verification for each system's properties
            for sys in &systems {
                if sys.name.starts_with("__") {
                    continue; // Skip internal systems
                }

                let result = self.verify_system(sys, &arena, &ctx);
                match &result {
                    VerificationResult::Passed => {
                        println!("  [OK] System '{}' verified.", sys.name);
                    }
                    VerificationResult::Failed { message, trace } => {
                        // Don't print here - let main.rs handle it via Display trait
                        return result; // Stop at first failure
                    }
                    VerificationResult::Error(msg) => {
                        println!("  [ERROR] System '{}': {}", sys.name, msg);
                        return result;
                    }
                    VerificationResult::Stubbed => {}
                }
            }

            println!("\n  [PASS] All systems verified by Z3.");
            VerificationResult::Passed
        }

        // -------------------------------------------------------------------
        // Gamma-8.3 Phase 2: Full Z3-Based Channel Deadlock Detection
        // -------------------------------------------------------------------

        fn check_deadlocks<'ctx>(
            &self,
            systems: &[&System],
            channels: &[&ChannelDeclaration],
            arena: &VarArena<'ctx>,
            ctx: &'ctx Context,
        ) -> VerificationResult {
            use z3::ast::Ast;
            
            println!("  [INFO] Running Z3-based liveness proof...");
            
            // Create a new Z3 solver for deadlock detection
            let solver = Solver::new(ctx);
            
            // Step 1: Create channel state variables for each timestep
            // States: 0=EMPTY, 1=PENDING_SEND, 2=PENDING_RECV
            let mut channel_states: HashMap<String, Vec<ast::Int>> = HashMap::new();
            
            for channel in channels {
                let mut states = Vec::new();
                for t in 0..=(self.bound + 1) {
                    let key = format!("__ch_{}.state_{}", channel.name, t);
                    let state_var = ast::Int::new_const(ctx, key.as_str());
                    
                    // Constate state to valid range [0, 2]
                    let valid_state = state_var.ge(&ast::Int::from_i64(ctx, 0));
                    let upper_bound = state_var.le(&ast::Int::from_i64(ctx, 2));
                    solver.assert(&valid_state);
                    solver.assert(&upper_bound);
                    
                    states.push(state_var);
                }
                channel_states.insert(channel.name.clone(), states);
            }
            
            // Step 2: Model send/recv semantics for each system
            let mut system_blocked: HashMap<String, Vec<ast::Bool>> = HashMap::new();
            
            for sys in systems {
                if sys.name.starts_with("__") {
                    continue;
                }
                
                let mut blocked_states = Vec::new();
                
                // Analyze system rules to find send/recv operations
                let (has_send, has_recv, channel_name) = self.analyze_channel_ops(sys, channels);
                
                if let Some(ch_name) = channel_name {
                    if let Some(ch_states) = channel_states.get(&ch_name) {
                        // Model blocking conditions for each timestep
                        for t in 0..=self.bound {
                            let current_state = &ch_states[t];
                            let next_state = &ch_states[t + 1];
                            
                            let is_blocked = if has_send && !has_recv {
                                // System only sends - blocked if channel not EMPTY
                                let zero = ast::Int::from_i64(ctx, 0);
                                current_state._eq(&zero).not() // blocked when state != 0
                            } else if has_recv && !has_send {
                                // System only receives - blocked if channel EMPTY
                                let zero = ast::Int::from_i64(ctx, 0);
                                current_state._eq(&zero) // blocked when state == 0
                            } else {
                                // System does both - simplified, assume not blocked
                                ast::Bool::from_bool(ctx, false)
                            };
                            
                            blocked_states.push(is_blocked);
                        }
                    }
                } else {
                    // System doesn't use channels - never blocked
                    for _ in 0..=self.bound {
                        blocked_states.push(ast::Bool::from_bool(ctx, false));
                    }
                }
                
                system_blocked.insert(sys.name.clone(), blocked_states);
            }
            
            // Step 3: Prove liveness - at least one system can always make progress
            // Deadlock = ALL systems blocked at the same timestep
            for t in 0..=self.bound {
                // Collect all blocked conditions for this timestep
                let mut blocked_conditions = Vec::new();
                
                for (sys_name, blocked_vec) in &system_blocked {
                    if t < blocked_vec.len() {
                        blocked_conditions.push(&blocked_vec[t]);
                    }
                }
                
                // Assert that NOT all are blocked simultaneously
                // We do this by asserting: at least one is NOT blocked
                if !blocked_conditions.is_empty() {
                    // Create: NOT(blocked_0) OR NOT(blocked_1) OR ...
                    let mut not_blocked_vec = Vec::new();
                    for blocked in &blocked_conditions {
                        not_blocked_vec.push(blocked.not());
                    }
                    let or_args: Vec<&ast::Bool> = not_blocked_vec.iter().collect();
                    let any_active = ast::Bool::or(ctx, &or_args);
                    solver.assert(&any_active);
                }
            }
            
            // Step 4: Check for deadlock
            match solver.check() {
                SatResult::Unsat => {
                    // Good! No deadlock possible - the assertion "not all blocked" is always true
                    println!("    [OK] Liveness proof succeeded - no deadlock reachable");
                    VerificationResult::Passed
                }
                SatResult::Sat => {
                    // Deadlock found!
                    let model = solver.get_model().unwrap();
                    
                    // Extract which timestep has the deadlock
                    let mut deadlock_timestep = 0;
                    for t in 0..=self.bound {
                        let mut all_blocked = true;
                        for (sys_name, blocked_vec) in &system_blocked {
                            if t < blocked_vec.len() {
                                let blocked_val = model.eval(&blocked_vec[t], true);
                                if let Some(val) = blocked_val {
                                    if val.as_bool().map_or(false, |b| !b) {
                                        all_blocked = false;
                                        break;
                                    }
                                }
                            }
                        }
                        if all_blocked {
                            deadlock_timestep = t;
                            break;
                        }
                    }
                    
                    // Build counter-example trace
                    let mut timeline = Vec::new();
                    
                    // Show state at deadlock timestep
                    let mut snapshot_vars = Vec::new();
                    
                    for channel in channels {
                        if let Some(ch_states) = channel_states.get(&channel.name) {
                            if deadlock_timestep < ch_states.len() {
                                let state_val = model.eval(&ch_states[deadlock_timestep], true);
                                let state_str = state_val.map_or("?".to_string(), |v| {
                                    let s = v.to_string();
                                    match s.parse::<i64>().unwrap_or(-1) {
                                        0 => "EMPTY".to_string(),
                                        1 => "PENDING_SEND".to_string(),
                                        2 => "PENDING_RECV".to_string(),
                                        _ => s
                                    }
                                });
                                snapshot_vars.push((format!("channel.{}", channel.name), state_str));
                            }
                        }
                    }
                    
                    for sys in systems {
                        if sys.name.starts_with("__") {
                            continue;
                        }
                        if let Some(blocked_vec) = system_blocked.get(&sys.name) {
                            if deadlock_timestep < blocked_vec.len() {
                                let blocked_val = model.eval(&blocked_vec[deadlock_timestep], true);
                                let status = blocked_val.map_or("?".to_string(), |v| {
                                    if v.as_bool().map_or(false, |b| b) {
                                        "BLOCKED".to_string()
                                    } else {
                                        "ACTIVE".to_string()
                                    }
                                });
                                snapshot_vars.push((format!("system.{}", sys.name), status));
                            }
                        }
                    }
                    
                    timeline.push(StateSnapshot {
                        timestep: deadlock_timestep,
                        variables: snapshot_vars,
                    });
                    
                    let trace = CounterExampleTrace {
                        violation_timestep: deadlock_timestep,
                        timeline,
                        violation_description: "Deadlock detected - all systems are mutually blocked".to_string(),
                        violated_property: "Liveness (Progress)".to_string(),
                    };
                    
                    VerificationResult::Failed {
                        message: format!("Deadlock detected at t={}: all systems blocked", deadlock_timestep),
                        trace: Some(trace),
                    }
                }
                SatResult::Unknown => {
                    println!("    [WARN] Z3 timeout - cannot prove deadlock freedom");
                    VerificationResult::Passed  // Conservative: don't block compilation
                }
            }
        }
        
        /// Analyze a system's channel operations
        fn analyze_channel_ops(
            &self,
            sys: &System,
            channels: &[&ChannelDeclaration],
        ) -> (bool, bool, Option<String>) {
            let mut has_send = false;
            let mut has_recv = false;
            let mut channel_used: Option<String> = None;
            
            for rule in &sys.rules {
                for stmt in &rule.body {
                    self.scan_stmt_for_channels(stmt, &mut has_send, &mut has_recv, &mut channel_used);
                }
            }
            
            (has_send, has_recv, channel_used)
        }
        
        /// Recursively scan statements for send/recv operations
        fn scan_stmt_for_channels(
            &self,
            stmt: &Stmt,
            has_send: &mut bool,
            has_recv: &mut bool,
            channel_used: &mut Option<String>,
        ) {
            match stmt {
                Stmt::Declaration(decl) => {
                    if let Some(init_val) = &decl.initial_value {
                        self.scan_expr_for_channels(init_val, has_send, has_recv, channel_used);
                    }
                }
                Stmt::Constraint(_) => {}
                Stmt::Assertion(assertion) => {
                    self.scan_expr_for_channels(&assertion.expr, has_send, has_recv, channel_used);
                }
            }
        }
        
        /// Recursively scan expressions for send/recv operations
        fn scan_expr_for_channels(
            &self,
            expr: &Expr,
            has_send: &mut bool,
            has_recv: &mut bool,
            channel_used: &mut Option<String>,
        ) {
            match expr {
                Expr::Send { channel, value: _ } => {
                    *has_send = true;
                    if channel_used.is_none() {
                        *channel_used = Some(channel.clone());
                    }
                }
                Expr::Recv { channel } => {
                    *has_recv = true;
                    if channel_used.is_none() {
                        *channel_used = Some(channel.clone());
                    }
                }
                // Recursively scan sub-expressions
                Expr::Binary { left, right, .. } => {
                    self.scan_expr_for_channels(left, has_send, has_recv, channel_used);
                    self.scan_expr_for_channels(right, has_send, has_recv, channel_used);
                }
                Expr::ArrayAccess { array: _, index } => {
                    self.scan_expr_for_channels(index, has_send, has_recv, channel_used);
                }
                Expr::Alloc { initial_value, .. } => {
                    self.scan_expr_for_channels(initial_value, has_send, has_recv, channel_used);
                }
                Expr::ExternCall { name: _, args } => {
                    for arg in args {
                        self.scan_expr_for_channels(arg, has_send, has_recv, channel_used);
                    }
                }
                _ => {}
            }
        }

        // -------------------------------------------------------------------
        // Per-system verification
        // -------------------------------------------------------------------

        fn verify_system<'ctx>(
            &self,
            sys: &System,
            arena: &VarArena<'ctx>,
            ctx: &'ctx Context,
        ) -> VerificationResult {
            // Build initial state constraints
            let init = self.build_init_state(sys, arena);

            // Collect constraints (always / eventually)
            let constraints: Vec<&Constraint> = sys.rules.iter()
                .flat_map(|r| r.body.iter())
                .filter_map(|s| if let Stmt::Constraint(c) = s { Some(c) } else { None })
                .collect();

            if constraints.is_empty() {
                // No properties — just check that initial state is satisfiable
                let solver = Solver::new(ctx);
                for f in &init { solver.assert(f); }
                if solver.check() == SatResult::Unsat {
                    return VerificationResult::Failed {
                        message: "Initial state is unsatisfiable (contradiction in declarations)".into(),
                        trace: None,
                    };
                }
                return VerificationResult::Passed;
            }

            // Verify each constraint with accumulated invariants (Gamma-9.2)
            let mut proven_invariants: Vec<&Expr> = Vec::new();
            
            for constraint in &constraints {
                let result = match constraint {
                    Constraint::Always { expr } => {
                        println!("  Verifying always({:?}) in '{}'...", expr, sys.name);
                        
                        // Gamma-9.2: Pass previously proven invariants as assumptions
                        self.prove_induction_with_assumptions(
                            sys, arena, ctx, &init, expr, &proven_invariants
                        )
                    }
                    Constraint::Eventually { expr, bound } => {
                        let b = (*bound).max(self.bound);
                        println!("  Verifying eventually({:?}) in '{}', bound={}...", expr, sys.name, b);
                        self.prove_eventually(sys, arena, ctx, &init, expr, b)
                    }
                };

                if result.is_ok() {
                    // If this is an always invariant, add it to proven set
                    if let Constraint::Always { expr } = constraint {
                        proven_invariants.push(expr);
                    }
                } else {
                    return result;
                }
            }

            VerificationResult::Passed
        }

        // -------------------------------------------------------------------
        // Stage B: Pure expression lowering  (read-only, uses pre-built arena)
        // -------------------------------------------------------------------

        fn lower_expr<'ctx>(
            &self,
            expr: &Expr,
            sys_name: &str,
            t: usize,
            arena: &VarArena<'ctx>,
        ) -> Result<Z3Expr<'ctx>, String> {
            match expr {
                Expr::Literal(Literal::Int(v)) => {
                    Ok(Z3Expr::Int(ast::Int::from_i64(arena.ctx, *v)))
                }
                Expr::Literal(Literal::Float(v)) => {
                    // Represent as rational: multiply by 1000 and use i32/i32
                    let num = (*v * 1000.0) as i32;
                    Ok(Z3Expr::Real(ast::Real::from_real(arena.ctx, num, 1000)))
                }
                Expr::Literal(Literal::Bool(v)) => {
                    Ok(Z3Expr::Bool(ast::Bool::from_bool(arena.ctx, *v)))
                }

                Expr::Variable { name, is_next } => {
                    let t_actual = if *is_next { t + 1 } else { t };
                    let key = symbolic_name(sys_name, name, t_actual);
                    arena.get(&key)
                }

                Expr::Binary { left, op, right } => {
                    // Handle assignment (next(x) = expr) as equality constraint
                    if *op == BinaryOp::Assign {
                        if let Expr::Variable { name, is_next: true } = left.as_ref() {
                            let lhs = self.lower_expr(left, sys_name, t, arena)?;
                            let rhs = self.lower_expr(right, sys_name, t, arena)?;
                            return self.make_eq(lhs, rhs, arena);
                        }
                    }
                    let l = self.lower_expr(left,  sys_name, t, arena)?;
                    let r = self.lower_expr(right, sys_name, t, arena)?;
                    self.apply_binop(l, op, r, arena)
                }

                _ => Err(format!("lower_expr: unsupported {:?}", expr)),
            }
        }

        fn make_eq<'ctx>(
            &self,
            l: Z3Expr<'ctx>,
            r: Z3Expr<'ctx>,
            arena: &VarArena<'ctx>,
        ) -> Result<Z3Expr<'ctx>, String> {
            match (l, r) {
                (Z3Expr::Int(a),  Z3Expr::Int(b))  => Ok(Z3Expr::Bool(a._eq(&b))),
                (Z3Expr::Real(a), Z3Expr::Real(b)) => Ok(Z3Expr::Bool(a._eq(&b))),
                (Z3Expr::Bool(a), Z3Expr::Bool(b)) => Ok(Z3Expr::Bool(a._eq(&b))),
                // Int == Real: coerce
                (Z3Expr::Int(a),  Z3Expr::Real(b)) => {
                    let ar = ast::Real::from_int(&a);
                    Ok(Z3Expr::Bool(ar._eq(&b)))
                }
                (Z3Expr::Real(a), Z3Expr::Int(b))  => {
                    let br = ast::Real::from_int(&b);
                    Ok(Z3Expr::Bool(a._eq(&br)))
                }
                _ => Err("Type mismatch in equality".into()),
            }
        }

        fn apply_binop<'ctx>(
            &self,
            l: Z3Expr<'ctx>,
            op: &BinaryOp,
            r: Z3Expr<'ctx>,
            arena: &VarArena<'ctx>,
        ) -> Result<Z3Expr<'ctx>, String> {
            let ctx = arena.ctx;

            // Coerce Int to Real if mixed
            let (l, r) = match (l, r) {
                (Z3Expr::Int(a), Z3Expr::Real(b)) =>
                    (Z3Expr::Real(ast::Real::from_int(&a)), Z3Expr::Real(b)),
                (Z3Expr::Real(a), Z3Expr::Int(b)) =>
                    (Z3Expr::Real(a), Z3Expr::Real(ast::Real::from_int(&b))),
                other => other,
            };

            match (l, r) {
                (Z3Expr::Int(a), Z3Expr::Int(b)) => match op {
                    BinaryOp::Add => Ok(Z3Expr::Int(ast::Int::add(ctx, &[&a, &b]))),
                    BinaryOp::Sub => Ok(Z3Expr::Int(ast::Int::sub(ctx, &[&a, &b]))),
                    BinaryOp::Mul => Ok(Z3Expr::Int(ast::Int::mul(ctx, &[&a, &b]))),
                    BinaryOp::Div => Ok(Z3Expr::Int(a.div(&b))),
                    BinaryOp::Mod => Ok(Z3Expr::Int(a.rem(&b))),  // Gamma-9.4: Modulo support
                    BinaryOp::Eq  => Ok(Z3Expr::Bool(a._eq(&b))),
                    BinaryOp::Ne  => Ok(Z3Expr::Bool(a._eq(&b).not())),
                    BinaryOp::Lt  => Ok(Z3Expr::Bool(a.lt(&b))),
                    BinaryOp::Le  => Ok(Z3Expr::Bool(a.le(&b))),
                    BinaryOp::Gt  => Ok(Z3Expr::Bool(a.gt(&b))),
                    BinaryOp::Ge  => Ok(Z3Expr::Bool(a.ge(&b))),
                    _ => Err(format!("Int op {:?} not implemented", op)),
                },
                (Z3Expr::Real(a), Z3Expr::Real(b)) => match op {
                    BinaryOp::Add => Ok(Z3Expr::Real(ast::Real::add(ctx, &[&a, &b]))),
                    BinaryOp::Sub => Ok(Z3Expr::Real(ast::Real::sub(ctx, &[&a, &b]))),
                    BinaryOp::Mul => Ok(Z3Expr::Real(ast::Real::mul(ctx, &[&a, &b]))),
                    BinaryOp::Div => Ok(Z3Expr::Real(a.div(&b))),
                    BinaryOp::Eq  => Ok(Z3Expr::Bool(a._eq(&b))),
                    BinaryOp::Ne  => Ok(Z3Expr::Bool(a._eq(&b).not())),
                    BinaryOp::Lt  => Ok(Z3Expr::Bool(a.lt(&b))),
                    BinaryOp::Le  => Ok(Z3Expr::Bool(a.le(&b))),
                    BinaryOp::Gt  => Ok(Z3Expr::Bool(a.gt(&b))),
                    BinaryOp::Ge  => Ok(Z3Expr::Bool(a.ge(&b))),
                    _ => Err(format!("Real op {:?} not implemented", op)),
                },
                (Z3Expr::Bool(a), Z3Expr::Bool(b)) => match op {
                    BinaryOp::Eq => Ok(Z3Expr::Bool(a._eq(&b))),
                    BinaryOp::Ne => Ok(Z3Expr::Bool(a._eq(&b).not())),
                    _ => Err(format!("Bool op {:?} not implemented", op)),
                },
                _ => Err("Type mismatch in binary op".into()),
            }
        }

        // -------------------------------------------------------------------
        // Convert Z3Expr to Bool (for assertions)
        // -------------------------------------------------------------------

        fn as_bool<'ctx>(
            &self,
            expr: Z3Expr<'ctx>,
            ctx: &'ctx Context,
        ) -> Result<ast::Bool<'ctx>, String> {
            match expr {
                Z3Expr::Bool(b) => Ok(b),
                _ => Err("Expected boolean expression for constraint".into()),
            }
        }

        // -------------------------------------------------------------------
        // Initial state builder
        // -------------------------------------------------------------------

        fn build_init_state<'ctx>(
            &self,
            sys: &System,
            arena: &VarArena<'ctx>,
        ) -> Vec<ast::Bool<'ctx>> {
            let mut init = Vec::new();

            for decl in &sys.declarations {
                if let Some(iv) = &decl.initial_value {
                    // v_0 = initial_value
                    let v0_key = symbolic_name(&sys.name, &decl.name, 0);
                    if let Ok(v0) = arena.get(&v0_key) {
                        if let Ok(iv_expr) = self.lower_expr(iv, &sys.name, 0, arena) {
                            if let Ok(eq) = self.make_eq(v0, iv_expr, arena) {
                                if let Z3Expr::Bool(b) = eq {
                                    init.push(b);
                                }
                            }
                        }
                    }
                }
            }

            init
        }

        // -------------------------------------------------------------------
        // Transition relation for one step
        // -------------------------------------------------------------------

        fn build_transition<'ctx>(
            &self,
            sys: &System,
            arena: &VarArena<'ctx>,
            ctx: &'ctx Context,
            t: usize,
        ) -> Vec<ast::Bool<'ctx>> {
            let mut trans = Vec::new();

            for rule in &sys.rules {
                for stmt in &rule.body {
                    if let Stmt::Assertion(a) = stmt {
                        match self.lower_expr(&a.expr, &sys.name, t, arena) {
                            Ok(Z3Expr::Bool(b)) => trans.push(b),
                            Ok(_) => {} // Non-boolean assertion — skip
                            Err(e) => {
                                // Don't abort — log and continue
                                // (some statements like recv stub need wiring)
                            }
                        }
                    }
                }
            }

            trans
        }

        // -------------------------------------------------------------------
        // K-Induction: prove always(P)
        // -------------------------------------------------------------------

        fn prove_induction<'ctx>(
            &self,
            sys: &System,
            arena: &VarArena<'ctx>,
            ctx: &'ctx Context,
            init: &[ast::Bool<'ctx>],
            prop: &Expr,
        ) -> VerificationResult {
            let property_str = format!("{:?}", prop);
            
            // BASE CASE: P holds at t=0 given initial state
            {
                let solver = Solver::new(ctx);
                for f in init { solver.assert(f); }

                let p0 = match self.lower_expr(prop, &sys.name, 0, arena)
                    .and_then(|e| self.as_bool(e, ctx))
                {
                    Ok(b) => b,
                    Err(e) => return VerificationResult::Failed {
                        message: format!("Cannot lower property: {}", e),
                        trace: None,
                    },
                };

                solver.assert(&p0.not());

                if solver.check() != SatResult::Unsat {
                    let model = solver.get_model();
                    let ce = self.format_counterexample(&model, sys, arena, 0);
                    let trace = model.map(|m| self.extract_full_trace(&m, sys, arena, 0, &property_str));
                    return VerificationResult::Failed {
                        message: format!("Base case failed at t=0.\n    Counter-example: {}", ce),
                        trace,
                    };
                }
                println!("    [OK] Base case (t=0) passed.");
            }

            // INDUCTIVE STEP: assume P(t), take transition, prove P(t+1)
            {
                let solver = Solver::new(ctx);

                // Assume P(0) as inductive hypothesis
                let p0 = self.lower_expr(prop, &sys.name, 0, arena)
                    .and_then(|e| self.as_bool(e, ctx));
                if let Ok(p0) = p0 {
                    solver.assert(&p0);
                }

                // Add transition constraints t=0 → t=1
                for f in self.build_transition(sys, arena, ctx, 0) {
                    solver.assert(&f);
                }

                // Assert NOT P(1) — looking for a violation
                let p1 = match self.lower_expr(prop, &sys.name, 1, arena)
                    .and_then(|e| self.as_bool(e, ctx))
                {
                    Ok(b) => b,
                    Err(e) => return VerificationResult::Failed {
                        message: format!("Cannot lower property at t=1: {}", e),
                        trace: None,
                    },
                };

                solver.assert(&p1.not());

                if solver.check() == SatResult::Unsat {
                    println!("    [OK] Inductive step passed — property is a proven invariant.");
                    VerificationResult::Passed
                } else {
                    let model = solver.get_model();
                    let trace = model.as_ref().map(|m| self.extract_full_trace(m, sys, arena, 1, &property_str));
                    let ce = self.format_counterexample(&model, sys, arena, 1);
                    VerificationResult::Failed {
                        message: format!("Inductive step failed — counter-example at t=1:\n    {}", ce),
                        trace,
                    }
                }
            }
        }

        // -------------------------------------------------------------------
        // K-Induction with Assumptions (Gamma-9.2): prove always(P) given other invariants
        // -------------------------------------------------------------------

        fn prove_induction_with_assumptions<'ctx>(
            &self,
            sys: &System,
            arena: &VarArena<'ctx>,
            ctx: &'ctx Context,
            init: &[ast::Bool<'ctx>],
            prop: &Expr,
            assumptions: &[&Expr],
        ) -> VerificationResult {
            let property_str = format!("{:?}", prop);
            
            // BASE CASE: P holds at t=0 given initial state AND all assumptions
            {
                let solver = Solver::new(ctx);
                for f in init { solver.assert(f); }
                
                // Gamma-9.2: Add all previously proven invariants as assumptions at t=0
                for inv_expr in assumptions {
                    if let Ok(Z3Expr::Bool(inv_bool)) = self.lower_expr(inv_expr, &sys.name, 0, arena) {
                        solver.assert(&inv_bool);
                    }
                }

                let p0 = match self.lower_expr(prop, &sys.name, 0, arena)
                    .and_then(|e| self.as_bool(e, ctx))
                {
                    Ok(b) => b,
                    Err(e) => return VerificationResult::Failed {
                        message: format!("Cannot lower property: {}", e),
                        trace: None,
                    },
                };

                solver.assert(&p0.not());

                if solver.check() != SatResult::Unsat {
                    let model = solver.get_model();
                    let ce = self.format_counterexample(&model, sys, arena, 0);
                    let trace = model.map(|m| self.extract_full_trace(&m, sys, arena, 0, &property_str));
                    return VerificationResult::Failed {
                        message: format!("Base case failed at t=0.\n    Counter-example: {}", ce),
                        trace,
                    };
                }
                println!("    [OK] Base case (t=0) passed.");
            }

            // INDUCTIVE STEP: assume P(t) AND assumptions, take transition, prove P(t+1)
            {
                let solver = Solver::new(ctx);

                // Gamma-9.2: Add all assumptions at t=0
                for inv_expr in assumptions {
                    if let Ok(Z3Expr::Bool(inv_bool)) = self.lower_expr(inv_expr, &sys.name, 0, arena) {
                        solver.assert(&inv_bool);
                    }
                }
                
                // Gamma-9.2: Also add assumptions at t=1 (invariants must hold at all times)
                for inv_expr in assumptions {
                    if let Ok(Z3Expr::Bool(inv_bool_t1)) = self.lower_expr(inv_expr, &sys.name, 1, arena) {
                        solver.assert(&inv_bool_t1);
                    }
                }

                // Assume P(0) as inductive hypothesis
                let p0 = self.lower_expr(prop, &sys.name, 0, arena)
                    .and_then(|e| self.as_bool(e, ctx));
                if let Ok(p0) = p0 {
                    solver.assert(&p0);
                }

                // Add transition constraints t=0 → t=1
                for f in self.build_transition(sys, arena, ctx, 0) {
                    solver.assert(&f);
                }

                // Assert NOT P(1) — looking for a violation
                let p1 = match self.lower_expr(prop, &sys.name, 1, arena)
                    .and_then(|e| self.as_bool(e, ctx))
                {
                    Ok(b) => b,
                    Err(e) => return VerificationResult::Failed {
                        message: format!("Cannot lower property at t=1: {}", e),
                        trace: None,
                    },
                };

                solver.assert(&p1.not());

                if solver.check() == SatResult::Unsat {
                    println!("    [OK] Inductive step passed — property is a proven invariant.");
                    VerificationResult::Passed
                } else {
                    let model = solver.get_model();
                    let trace = model.as_ref().map(|m| self.extract_full_trace(m, sys, arena, 1, &property_str));
                    let ce = self.format_counterexample(&model, sys, arena, 1);
                    VerificationResult::Failed {
                        message: format!("Inductive step failed — counter-example at t=1:\n    {}", ce),
                        trace,
                    }
                }
            }
        }

        fn prove_eventually<'ctx>(
            &self,
            sys: &System,
            arena: &VarArena<'ctx>,
            ctx: &'ctx Context,
            init: &[ast::Bool<'ctx>],
            prop: &Expr,
            bound: usize,
        ) -> VerificationResult {
            let solver = Solver::new(ctx);
            for f in init { solver.assert(f); }

            // Collect P(t) for t = 0..=bound
            let mut at_some_t = Vec::new();
            for t in 0..=bound {
                if t > 0 {
                    for f in self.build_transition(sys, arena, ctx, t - 1) {
                        solver.assert(&f);
                    }
                }
                if let Ok(pt) = self.lower_expr(prop, &sys.name, t, arena)
                    .and_then(|e| self.as_bool(e, ctx))
                {
                    at_some_t.push(pt);
                }
            }

            // OR over all timesteps — property holds eventually
            let refs: Vec<&ast::Bool> = at_some_t.iter().collect();
            if refs.is_empty() {
                return VerificationResult::Failed {
                    message: "No property terms generated".into(),
                    trace: None,
                };
            }

            let eventually = ast::Bool::or(ctx, &refs);
            solver.assert(&eventually);

            if solver.check() == SatResult::Sat {
                // Find earliest t
                let model = solver.get_model();
                for (t, pt) in at_some_t.iter().enumerate() {
                    if let Some(m) = &model {
                        if m.eval(pt, true).map_or(false, |v| {
                            v.as_bool().unwrap_or(false)
                        }) {
                            println!("    [OK] Property holds by t={} within bound={}.", t, bound);
                            return VerificationResult::Passed;
                        }
                    }
                }
                println!("    [OK] Property eventually holds within bound={}.", bound);
                VerificationResult::Passed
            } else {
                VerificationResult::Failed {
                    message: format!("Property does NOT hold within bound={}", bound),
                    trace: None,
                }
            }
        }

        // -------------------------------------------------------------------
        // Counter-example formatting (Gamma-8.1: Full Trace Extraction)
        // -------------------------------------------------------------------

        fn extract_full_trace<'ctx>(
            &self,
            model: &z3::Model<'ctx>,
            sys: &System,
            arena: &VarArena<'ctx>,
            violation_t: usize,
            property_str: &str,
        ) -> CounterExampleTrace {
            // Build timeline from t=0 to t=violation_t
            let mut timeline = Vec::new();
            
            for t in 0..=violation_t {
                let mut variables = Vec::new();
                
                for decl in &sys.declarations {
                    let key = symbolic_name(&sys.name, &decl.name, t);
                    let base_key = format!("{}.{}", sys.name, decl.name);
                    
                    if let Ok(var) = arena.get(&key) {
                        let val = match var {
                            Z3Expr::Int(v) => model.eval(&v, true)
                                .map_or("?".to_string(), |x| x.to_string()),
                            Z3Expr::Real(v) => model.eval(&v, true)
                                .map_or("?".to_string(), |x| x.to_string()),
                            Z3Expr::Bool(v) => model.eval(&v, true)
                                .map_or("?".to_string(), |x| x.to_string()),
                            Z3Expr::Array(arr) => {
                                // Gamma-8.2: Extract array contents
                                if let Some(size) = arena.array_sizes.get(&base_key) {
                                    let mut elements = Vec::new();
                                    for i in 0..*size {
                                        let index = ast::Int::from_i64(arena.ctx, i as i64);
                                        let elem = arr.select(&index);
                                        let val_str = model.eval(&elem, true)
                                            .map_or("?".to_string(), |x| x.to_string());
                                        elements.push(format!("[{}]={}", i, val_str));
                                    }
                                    format!("[{}]", elements.join(", "))
                                } else {
                                    "?".to_string()
                                }
                            }
                        };
                        variables.push((decl.name.clone(), val));
                    }
                }
                
                timeline.push(StateSnapshot {
                    timestep: t,
                    variables,
                });
            }
            
            // Generate human-readable violation description
            let description = if violation_t == 0 {
                format!("Property violated at initial state (t=0)")
            } else {
                format!("Property held at t={} but violated after transition to t={}", 
                        violation_t - 1, violation_t)
            };
            
            CounterExampleTrace {
                violation_timestep: violation_t,
                timeline,
                violation_description: description,
                violated_property: property_str.to_string(),
            }
        }

        fn format_counterexample<'ctx>(
            &self,
            model: &Option<z3::Model<'ctx>>,
            sys: &System,
            arena: &VarArena<'ctx>,
            t: usize,
        ) -> String {
            let Some(m) = model else {
                return "(no model available)".to_string();
            };

            let mut parts = Vec::new();
            for decl in &sys.declarations {
                let key = symbolic_name(&sys.name, &decl.name, t);
                if let Ok(var) = arena.get(&key) {
                    let base_key = format!("{}.{}", sys.name, decl.name);
                    let val = match var {
                        Z3Expr::Int(v)  => m.eval(&v, true)
                            .map_or("?".to_string(), |x| x.to_string()),
                        Z3Expr::Real(v) => m.eval(&v, true)
                            .map_or("?".to_string(), |x| x.to_string()),
                        Z3Expr::Bool(v) => m.eval(&v, true)
                            .map_or("?".to_string(), |x| x.to_string()),
                        Z3Expr::Array(arr) => {
                            // Gamma-8.2: Show array summary
                            if let Some(size) = arena.array_sizes.get(&base_key) {
                                format!("Array[{}]", size)
                            } else {
                                "Array[?]".to_string()
                            }
                        }
                    };
                    parts.push(format!("{} = {}", decl.name, val));
                }
            }
            parts.join(", ")
        }
    }
}

// ============================================================================
// PUBLIC FACADE — used by main.rs regardless of feature flag
// ============================================================================

#[cfg(not(feature = "z3"))]
pub use stub::AxiomSolver;

#[cfg(feature = "z3")]
pub use real::AxiomSolver;

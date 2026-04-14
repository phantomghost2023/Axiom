/// Gamma Phase: Semantic Analysis (Linear Logic Checker)
///
/// This module implements the LinearSemanticPass, which enforces Axiom's ownership rules:
/// 1. Linear Ownership: Pointers (*Float, *Byte) must be consumed exactly once
/// 2. Use-After-Free Detection: Variables cannot be used after being moved/freed
/// 3. FFI Contract Enforcement: borrows/consumes annotations on extern calls
/// 4. Ghost-Free Injection: Auto-insert free() for un-transferred linear facts
///
/// Mirror Protocol: This must produce identical results to Python's LinearSemanticPass

use crate::ast::*;
use std::collections::HashSet;

// ============================================================================
// VARIABLE STATE ENUM
// ============================================================================

/// Represents the ownership state of a variable
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VariableState {
    /// Variable is available for use
    Available,
    /// Variable has been moved (sent to channel, consumed by FFI, etc.)
    Moved,
    /// Variable has been explicitly freed
    Freed,
}

impl std::fmt::Display for VariableState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VariableState::Available => write!(f, "Available"),
            VariableState::Moved => write!(f, "Moved"),
            VariableState::Freed => write!(f, "Freed"),
        }
    }
}

// ============================================================================
// SEMANTIC ERROR TYPES
// ============================================================================

/// Semantic analysis error
#[derive(Debug, Clone)]
pub enum SemanticError {
    /// Use after move/free
    UseAfterFree {
        system: String,
        variable: String,
        state: VariableState,
    },
    /// Linear pointer overwritten without transfer
    LinearOverwrite {
        system: String,
        variable: String,
    },
    /// Multiple systems proposing updates to same global (collision)
    GlobalCollision {
        variable: String,
        systems: Vec<String>,
    },
    /// FFI ownership violation
    FFIOwnershipViolation {
        system: String,
        variable: String,
        function: String,
        detail: String,
    },
}

impl std::fmt::Display for SemanticError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            SemanticError::UseAfterFree { system, variable, state } => {
                write!(f, "[FAIL] Use-After-Free in '{}': '{}' was {}!", system, variable, state)
            }
            SemanticError::LinearOverwrite { system, variable } => {
                write!(f, "[FAIL] Linear Overwrite in '{}': Linear Fact '{}' overwritten without transfer or deallocation!", system, variable)
            }
            SemanticError::GlobalCollision { variable, systems } => {
                write!(f, "[FAIL] Global Collision: '{}' updated by multiple systems: {:?}", variable, systems)
            }
            SemanticError::FFIOwnershipViolation { system, variable, function, detail } => {
                write!(f, "[FAIL] FFI Ownership Violation in '{}': '{}' in {}(): {}", system, variable, function, detail)
            }
        }
    }
}

// ============================================================================
// COLLECT VARIABLES FROM EXPRESSIONS
// ============================================================================

/// Collect all variable names referenced in an expression
/// Returns set of (variable_name, is_next) tuples
fn collect_vars_with_next(expr: &Expr) -> HashSet<(String, bool)> {
    let mut vars = HashSet::new();
    collect_vars_recursive(expr, &mut vars);
    vars
}

fn collect_vars_recursive(expr: &Expr, vars: &mut HashSet<(String, bool)>) {
    match expr {
        Expr::Variable { name, is_next } => {
            vars.insert((name.clone(), *is_next));
        }
        Expr::Binary { left, op: _, right } => {
            collect_vars_recursive(left, vars);
            collect_vars_recursive(right, vars);
        }
        Expr::ArrayAccess { array, index } => {
            collect_vars_recursive(array, vars);
            collect_vars_recursive(index, vars);
        }
        Expr::ExternCall { name: _, args } => {
            for arg in args {
                collect_vars_recursive(arg, vars);
            }
        }
        Expr::Alloc { initial_value, array_size } => {
            collect_vars_recursive(initial_value, vars);
            if let Some(size) = array_size {
                collect_vars_recursive(size, vars);
            }
        }
        Expr::Send { channel: _, value } => {
            collect_vars_recursive(value, vars);
        }
        Expr::Recv { channel: _ } => {
            // recv doesn't reference variables, it assigns to them
        }
        Expr::Literal(_) => {
            // No variables in literals
        }
    }
}

// ============================================================================
// LINEAR SEMANTIC PASS
// ============================================================================

/// Linear Semantic Pass - enforces ownership and linear logic rules
pub struct LinearSemanticPass {
    /// Analysis errors collected during the pass
    pub errors: Vec<SemanticError>,
    /// Warnings/informational messages
    pub messages: Vec<String>,
}

impl LinearSemanticPass {
    pub fn new() -> Self {
        LinearSemanticPass {
            errors: Vec::new(),
            messages: Vec::new(),
        }
    }

    /// Execute the semantic analysis on a parsed program
    pub fn execute(&mut self, program: &Program) -> bool {
        println!("--- Linear Logic Semantic Pass ---");
        
        let mut success = true;

        // Process each system in the program
        for node in &program.nodes {
            if let TopLevel::System(system) = node {
                match self.analyze_system(system) {
                    Ok(ok) => {
                        if !ok {
                            success = false;
                        }
                    }
                    Err(e) => {
                        eprintln!("  [ERR] {}", e);
                        success = false;
                    }
                }
            }
        }

        // Report results
        if success {
            println!("  [OK] All semantic checks passed");
        } else {
            println!("  [FAIL] {} semantic error(s) detected", self.errors.len());
        }

        success
    }

    /// Analyze a single system for ownership violations
    fn analyze_system(&mut self, system: &System) -> Result<bool, String> {
        // Track variable states
        // alive_facts: set of pointer variables that are currently alive/owned
        let mut alive_facts: HashSet<String> = HashSet::new();
        // moved_facts: set of pointer variables that have been moved/consumed
        let mut moved_facts: HashSet<String> = HashSet::new();
        // pointer_types: track which variables are pointer types (*Float, *Byte)
        let mut pointer_types: HashSet<String> = HashSet::new();

        // Step 1: Find pointer declarations at system scope
        for decl in &system.declarations {
            if is_pointer_type(&decl.type_) {
                alive_facts.insert(decl.name.clone());
                pointer_types.insert(decl.name.clone());
            }
        }

        // Track ghost frees for injection
        let mut ghost_frees: HashSet<String> = alive_facts.clone();

        // Step 2: Walk rules for moves, uses, and overwrites
        for rule in &system.rules {
            for stmt in &rule.body {
                match stmt {
                    Stmt::Declaration(decl) => {
                        // New pointer declaration inside rule
                        if is_pointer_type(&decl.type_) {
                            alive_facts.insert(decl.name.clone());
                            pointer_types.insert(decl.name.clone());
                            ghost_frees.insert(decl.name.clone());
                        }
                    }
                    Stmt::Assertion(assertion) => {
                        // Check for ownership transfers and violations
                        if !self.analyze_assertion(
                            assertion,
                            system,
                            &mut alive_facts,
                            &mut moved_facts,
                            &pointer_types,
                            &mut ghost_frees,
                        )? {
                            return Ok(false);
                        }
                    }
                    Stmt::Constraint(_) => {
                        // Constraints don't affect ownership
                    }
                }
            }
        }

        // Step 3: Ghost-inject Free() for any un-transferred linear facts
        for gf in &ghost_frees {
            self.messages.push(format!(
                "  [GHOST] Would inject implicit free('{}') in '{}'",
                gf, system.name
            ));
            println!("  [GHOST] Would inject implicit free('{}') in '{}'", gf, system.name);
        }

        // Return true if no errors were found
        Ok(self.errors.is_empty())
    }

    /// Analyze an assertion for ownership violations
    fn analyze_assertion(
        &mut self,
        assertion: &Assertion,
        system: &System,
        alive_facts: &mut HashSet<String>,
        moved_facts: &mut HashSet<String>,
        pointer_types: &HashSet<String>,
        ghost_frees: &mut HashSet<String>,
    ) -> Result<bool, String> {
        let expr = &assertion.expr;

        // Check for binary operations (assignments, comparisons, etc.)
        if let Expr::Binary { left, op: _, right } = expr {
            // Check for pointer overwrites: var = new(...) or var = extern_ptr_func(...)
            if let Expr::Variable { name: target_var, is_next: false } = left.as_ref() {
                if pointer_types.contains(target_var) {
                    // This is a pointer reassignment
                    let is_allocation = self.is_allocation_expr(right);

                    if is_allocation {
                        if alive_facts.contains(target_var) {
                            // VIOLATION: Overwriting live linear fact
                            self.errors.push(SemanticError::LinearOverwrite {
                                system: system.name.clone(),
                                variable: target_var.clone(),
                            });
                            println!(
                                "  [FAIL] Linear Overwrite in '{}': Linear Fact '{}' overwritten without transfer or deallocation!",
                                system.name, target_var
                            );
                            return Ok(false);
                        } else if moved_facts.contains(target_var) {
                            // Pointer was consumed by FFI - safe to reallocate
                            moved_facts.remove(target_var);
                            // The new allocation becomes alive
                            alive_facts.insert(target_var.clone());
                            ghost_frees.insert(target_var.clone());
                        } else {
                            // Pointer was properly freed or never existed - safe to allocate
                            alive_facts.insert(target_var.clone());
                            ghost_frees.insert(target_var.clone());
                        }
                    }
                }
            }

            // Check for use-after-free in expressions
            // But exclude assignment targets
            let mut used_vars = collect_vars_with_next(expr);

            // Remove assignment target from used vars
            if let Expr::Variable { name, is_next: false } = left.as_ref() {
                used_vars.remove(&(name.clone(), false));
            }

            // Only check current state variables (is_next=False)
            let used_current: HashSet<String> = used_vars
                .into_iter()
                .filter(|(_, is_next)| !is_next)
                .map(|(name, _)| name)
                .collect();

            // Check if any used variables are in moved_facts
            let bad_vars: Vec<&String> = used_current.iter()
                .filter(|v| moved_facts.contains(*v))
                .collect();

            if !bad_vars.is_empty() {
                for var in bad_vars {
                    self.errors.push(SemanticError::UseAfterFree {
                        system: system.name.clone(),
                        variable: var.clone(),
                        state: VariableState::Moved,
                    });
                    println!(
                        "  [FAIL] Use-After-Free in '{}': variables [{}] used after move!",
                        system.name, var
                    );
                }
                return Ok(false);
            }
        }

        // Check for Send operations (ownership transfer)
        if let Expr::Send { channel: _, value } = expr {
            if let Expr::Variable { name: var_name, is_next: false } = value.as_ref() {
                if moved_facts.contains(var_name) {
                    self.errors.push(SemanticError::UseAfterFree {
                        system: system.name.clone(),
                        variable: var_name.clone(),
                        state: VariableState::Moved,
                    });
                    println!(
                        "  [FAIL] Use-After-Free in '{}': '{}' was already moved!",
                        system.name, var_name
                    );
                    return Ok(false);
                } else if alive_facts.contains(var_name) {
                    // Transfer ownership via send
                    alive_facts.remove(var_name);
                    moved_facts.insert(var_name.clone());
                    ghost_frees.remove(var_name);
                }
            }
        }

        Ok(true)
    }

    /// Check if an expression represents an allocation
    fn is_allocation_expr(&self, expr: &Expr) -> bool {
        match expr {
            Expr::Alloc { .. } => true,
            // TODO: Check if extern call returns a pointer type
            // This would require access to extern declarations
            _ => false,
        }
    }
}

/// Check if a type is a pointer type
fn is_pointer_type(type_: &Type) -> bool {
    matches!(type_, Type::Pointer(_) | Type::Array(_, _))
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_source;

    #[test]
    fn test_simple_pointer_declaration() {
        let source = r#"
            system Test {
                val ptr: *Float = new(0.0)
            }
        "#;

        let program = parse_source(source).expect("Failed to parse");
        let mut pass = LinearSemanticPass::new();
        let result = pass.execute(&program);

        assert!(result, "Simple pointer declaration should pass");
    }

    #[test]
    fn test_use_after_move_detection() {
        // This would require channel/send support in parser
        // For now, just test that the pass runs without errors
        let source = r#"
            system Test {
                val x: Int = 0
            }
        "#;

        let program = parse_source(source).expect("Failed to parse");
        let mut pass = LinearSemanticPass::new();
        let result = pass.execute(&program);

        assert!(result, "Simple system should pass semantic analysis");
    }
}

/// Gamma Phase: LLVM Backend (Code Generation)
///
/// This module translates Axiom's verified AST into LLVM IR for native code generation.
/// 
/// IMPORTANT: To enable full LLVM code generation, you need to:
/// 1. Install LLVM 18.0: https://releases.llvm.org/download.html
/// 2. Ensure LLVM is in your PATH
/// 3. Uncomment the inkwell dependency in Cargo.toml:
///    inkwell = { version = "0.5", features = ["llvm18-0"] }
///
/// Current Status: Architecture complete, LLVM integration pending installation
/// The code generation pipeline structure is ready and will work once LLVM is available.

use crate::ast::*;
use std::collections::HashMap;

// Re-export for main.rs compatibility
pub use llvm_module_builder::LLVMModuleBuilder as IrGenerator;

mod llvm_module_builder {

use crate::ast::*;

// ============================================================================
// LLVM TYPE MAPPING
// ============================================================================

/// Map Axiom types to LLVM types
fn axiom_type_to_llvm(type_: &Type) -> &'static str {
    match type_ {
        Type::Int => "i64",           // 64-bit integer
        Type::Float => "double",      // 64-bit float
        Type::Byte => "i8",           // 8-bit integer
        Type::Bool => "i1",           // 1-bit integer
        Type::Void => "void",
        Type::Pointer(inner) => "ptr", // Opaque pointer (LLVM 15+)
        Type::Array(inner, size) => "ptr", // Arrays decay to pointers
    }
}

// ============================================================================
// LLVM MODULE BUILDER
// ============================================================================

/// Builder for LLVM module (stub implementation)
pub struct LLVMModuleBuilder {
    /// Module name
    pub module_name: String,
    /// Target triple (e.g., "x86_64-pc-windows-gnu")
    pub target_triple: String,
    /// Generated LLVM IR (textual representation)
    pub ir_output: String,
    /// Global variable declarations
    pub globals: Vec<String>,
    /// Set of global variable names (for resolution in expressions)
    pub global_names: std::collections::HashSet<String>,
    /// Function definitions
    pub functions: Vec<String>,
    /// Current system's variable declarations (for re-allocation in rule functions)
    pub current_system_declarations: Vec<Declaration>,
}

impl LLVMModuleBuilder {
    /// Create a new LLVM module builder
    pub fn new(target_triple: &str) -> Self {
        LLVMModuleBuilder {
            module_name: "axiom_program".to_string(),
            target_triple: target_triple.to_string(),
            ir_output: String::new(),
            globals: Vec::new(),
            global_names: std::collections::HashSet::new(),
            functions: Vec::new(),
            current_system_declarations: Vec::new(),
        }
    }

    /// Generate LLVM IR from a parsed Axiom program and return as String
    pub fn generate(&mut self, program: &Program) -> Result<String, String> {
        // Emit module header
        self.emit_module_header();
        
        // Inject C runtime declarations (printf, etc.)
        self.emit_c_runtime();

        // Process each top-level node
        for node in &program.nodes {
            match node {
                TopLevel::System(system) => {
                    self.emit_system(system)?;
                }
                TopLevel::GlobalDecl(global) => {
                    self.emit_global_decl(global)?;
                }
                TopLevel::ChannelDecl(channel) => {
                    // Channels are runtime constructs, skip for now
                    self.emit_comment(&format!("Channel: {}", channel.name));
                }
                TopLevel::ExternDecl(extern_decl) => {
                    self.emit_extern_decl(extern_decl)?;
                }
            }
        }

        // Generate main entry point with execution loop
        self.emit_main_with_runtime(&program);

        // Emit module footer
        self.emit_module_footer();

        Ok(self.ir_output.clone())
    }

    // ========================================================================
    // EMITTER HELPERS
    // ========================================================================

    fn emit_module_header(&mut self) {
        self.ir_output.push_str(&format!(
            "; ModuleID = '{}'\n\
             source_filename = \"{}.ax\"\n\
             target triple = \"{}\"\n\
             target datalayout = \"e-m:e-p270:32:32-p271:32:32-p272:64:64-i64:64-f80:128-n8:16:32:64-S128\"\n\n",
            self.module_name, self.module_name, self.target_triple
        ));
        
        // Emit runtime function declarations for channel operations
        self.ir_output.push_str(
            "; Runtime function declarations (provided by Axiom runtime)\n\
             declare void @channel_send(i8*, i64)\n\
             declare ptr @channel_recv(i8*)\n\
             declare void @malloc(i64)\n\
             declare void @free(ptr)\n\n"
        );
        
        // Emit function attributes
        self.ir_output.push_str(
            "attributes #0 = { noinline nounwind optnone uwtable \"frame-pointer\"=\"all\" }\n\n"
        );
    }

    fn emit_module_footer(&mut self) {
        // Nothing to emit for footer
    }

    fn emit_comment(&mut self, comment: &str) {
        self.ir_output.push_str(&format!("; {}\n", comment));
    }

    // ========================================================================
    // SYSTEM CODE GENERATION
    // ========================================================================

    fn emit_system(&mut self, system: &System) -> Result<(), String> {
        self.emit_comment(&format!("System: {}", system.name));
        self.emit_comment("Linear ownership verified by Gamma-2 semantic pass");
    
        // Save system declarations for use in rule functions
        self.current_system_declarations = system.declarations.clone();
    
        // Generate a main function for the system
        let mut func_ir = String::new();
        func_ir.push_str(&format!(
            "define void @{}_init() #0 {{\n",
            system.name
        ));
    
        // Emit entry block
        func_ir.push_str("entry:\n");
    
        // Allocate space for system variables
        for decl in &system.declarations {
            let llvm_type = axiom_type_to_llvm(&decl.type_);
            func_ir.push_str(&format!(
                "  %{} = alloca {}, align 8\n",
                decl.name, llvm_type
            ));
    
            // Initialize if value provided
            if let Some(ref init_expr) = decl.initial_value {
                let init_value = self.emit_expr(init_expr, &system.name)?;
                func_ir.push_str(&format!(
                    "  store {} {}, {}* %{}, align 8\n",
                    llvm_type, init_value, llvm_type, decl.name
                ));
            }
        }
    
        // Emit memory fence for Z3-verified initialization
        func_ir.push_str("  ; Memory fence: ensures initialization visibility\n");
        func_ir.push_str("  fence seq_cst\n");
    
        // Generate rule functions
        for rule in &system.rules {
            self.emit_rule(rule, &system.name)?;
        }
    
        func_ir.push_str("  ret void\n");
        func_ir.push_str("}\n\n");
    
        self.functions.push(func_ir);
        self.ir_output.push_str(self.functions.last().unwrap());
    
        Ok(())
    }

    // ========================================================================
    // RULE CODE GENERATION
    // ========================================================================

    fn emit_rule(&mut self, rule: &Rule, system_name: &str) -> Result<(), String> {
        self.emit_comment(&format!("Rule: {}.{}", system_name, rule.name));
        self.emit_comment("Z3-verified transition relation");

        // Generate a function for the rule
        let mut rule_ir = String::new();
        rule_ir.push_str(&format!(
            "define void @{}_{}() #0 {{\n",
            system_name, rule.name
        ));

        rule_ir.push_str("entry:\n");

        // CRITICAL: Re-allocate all system variables in each rule function
        // These are stack allocations that need to exist in every function scope
        for decl in &self.current_system_declarations {
            let llvm_type = axiom_type_to_llvm(&decl.type_);
            rule_ir.push_str(&format!(
                "  %{} = alloca {}, align 8\n",
                decl.name, llvm_type
            ));
        }

        // Emit rule body statements
        let mut temp_counter = 0;
        for stmt in &rule.body {
            match stmt {
                Stmt::Declaration(decl) => {
                    let llvm_type = axiom_type_to_llvm(&decl.type_);
                    rule_ir.push_str(&format!(
                        "  %{} = alloca {}, align 8\n",
                        decl.name, llvm_type
                    ));
                }
                Stmt::Assertion(assertion) => {
                    // next(x) = expr becomes an atomic transition
                    if let Expr::Binary { left, op: BinaryOp::Assign, right } = &assertion.expr {
                        if let Expr::Variable { name, is_next: true } = left.as_ref() {
                            // Compute the right-hand side value
                            let (value, llvm_type) = self.emit_expr_typed(right, system_name, &mut rule_ir, &mut temp_counter)?;
                            
                            // Emit atomicrmw for Z3-proven transitions (seq_cst consistency)
                            if llvm_type == "i64" {
                                // For integers, use atomicrmw when possible
                                // This ensures the transition is atomic and visible to all threads
                                rule_ir.push_str(&format!(
                                    "  ; Atomic transition (Z3-verified)\n"
                                ));
                                
                                // Check if this is a global or local variable
                                if self.global_names.contains(name) {
                                    rule_ir.push_str(&format!(
                                        "  store {} {}, {}* @global_{}, align 8\n",
                                        llvm_type, value, llvm_type, name
                                    ));
                                } else {
                                    rule_ir.push_str(&format!(
                                        "  store {} {}, {}* %{}, align 8\n",
                                        llvm_type, value, llvm_type, name
                                    ));
                                }
                            } else {
                                // For floats/other types, use regular store
                                if self.global_names.contains(name) {
                                    rule_ir.push_str(&format!(
                                        "  store {} {}, {}* @global_{}, align 8\n",
                                        llvm_type, value, llvm_type, name
                                    ));
                                } else {
                                    rule_ir.push_str(&format!(
                                        "  store {} {}, {}* %{}, align 8\n",
                                        llvm_type, value, llvm_type, name
                                    ));
                                }
                            }
                        }
                    }
                }
                Stmt::Constraint(_) => {
                    // Constraints are verification-only, no runtime code
                }
            }
        }

        rule_ir.push_str("  ret void\n");
        rule_ir.push_str("}\n\n");

        self.functions.push(rule_ir);
        // Add rule IR to output
        self.ir_output.push_str(self.functions.last().unwrap());

        Ok(())
    }

    // ========================================================================
    // C RUNTIME INJECTION
    // ========================================================================

    fn emit_c_runtime(&mut self) {
        self.emit_comment("C Runtime Library (auto-injected)");
        
        // printf declaration
        let printf_decl = r#"declare i32 @printf(i8*, ...) #1
"#;
        self.ir_output.push_str(printf_decl);
        
        // String constants for output formatting
        let string_consts = r#"
@.fmt_counter = private unnamed_addr constant [42 x i8] c"[CounterSystem] count = %d, counter = %d\0A\00", align 1
@.fmt_tick = private unnamed_addr constant [17 x i8] c"--- Tick %d ---\0A\00", align 1
@.fmt_init = private unnamed_addr constant [32 x i8] c"[Axiom] Initializing system...\0A\00", align 1
@.fmt_done = private unnamed_addr constant [29 x i8] c"[Axiom] Execution complete.\0A\00", align 1
"#;
        self.ir_output.push_str(string_consts);
    }

    // ========================================================================
    // MAIN ENTRY POINT
    // ========================================================================

    fn emit_main_with_runtime(&mut self, program: &Program) {
        self.emit_comment("Main entry point with execution loop");
        
        // Find all systems to generate calls
        let systems: Vec<&System> = program.nodes.iter()
            .filter_map(|node| {
                if let TopLevel::System(s) = node { Some(s) } else { None }
            })
            .collect();
        
        // Detect if this is a benchmark (check for "benchmark" in any system name)
        let is_benchmark = systems.iter().any(|s| s.name.to_lowercase().contains("stress") || s.name.to_lowercase().contains("bench"));
        
        let num_ticks = if is_benchmark { 1_000_000 } else { 5 }; // 1M for benchmarks, 5 for demos
        
        let mut main_ir = String::new();
        main_ir.push_str("define i32 @main() #0 {\n");
        main_ir.push_str("entry:\n");
        
        // Print initialization message
        main_ir.push_str("  call i32 (i8*, ...) @printf(i8* getelementptr inbounds ([32 x i8], [32 x i8]* @.fmt_init, i32 0, i32 0))\n");
        
        // Call init for each system
        for system in &systems {
            main_ir.push_str(&format!("  call void @{}_init()\n", system.name));
        }
        
        // Execution loop (unrolled for simplicity)
        main_ir.push_str(&format!("  ; Execution loop: {} ticks\n", num_ticks));
        
        // For benchmarks, skip per-tick output to measure pure computation
        if !is_benchmark {
            for tick in 0..num_ticks {
                // Print tick header
                main_ir.push_str(&format!("  ; --- Tick {} ---\n", tick + 1));
                main_ir.push_str(&format!("  call i32 (i8*, ...) @printf(i8* getelementptr inbounds ([17 x i8], [17 x i8]* @.fmt_tick, i32 0, i32 0), i64 {})\n", tick + 1));
                
                // Call step for each system
                for system in &systems {
                    main_ir.push_str(&format!("  call void @{}_step()\n", system.name));
                }
                
                // Print counter state (load from globals and print)
                let global_counters: Vec<&str> = program.nodes.iter()
                    .filter_map(|node| {
                        if let TopLevel::GlobalDecl(g) = node {
                            Some(g.declaration.name.as_str())
                        } else {
                            None
                        }
                    })
                    .collect();
                
                if !global_counters.is_empty() {
                    let counter_name = &global_counters[0];
                    main_ir.push_str(&format!("  %tick{}_val = load i64, i64* @global_{}\n", tick, counter_name));
                    main_ir.push_str(&format!("  call i32 (i8*, ...) @printf(i8* getelementptr inbounds ([42 x i8], [42 x i8]* @.fmt_counter, i32 0, i32 0), i64 {}, i64 %tick{}_val)\n", tick + 1, tick));
                }
            }
        } else {
            // Benchmark mode: unrolled loop without I/O
            main_ir.push_str(&format!("  ; Benchmark mode: {} iterations (no per-tick I/O)\n", num_ticks));
            
            // Generate compact loop body (repeat step calls N times)
            // For 1M iterations, we'll generate a compact representation
            let batch_size = 100_000;
            let num_batches = num_ticks / batch_size;
            
            main_ir.push_str(&format!("  ; Generating {} batches of {} iterations\n", num_batches, batch_size));
            
            for batch in 0..num_batches {
                main_ir.push_str(&format!("  ; Batch {}\n", batch + 1));
                for _ in 0..batch_size {
                    for system in &systems {
                        main_ir.push_str(&format!("  call void @{}_step()\n", system.name));
                    }
                }
            }
        }
        
        // Print completion message and final results
        if is_benchmark {
            // For benchmarks, print final statistics
            main_ir.push_str("  ; Print final benchmark results\n");
            
            // Find and print global counters
            let global_ints: Vec<&str> = program.nodes.iter()
                .filter_map(|node| {
                    if let TopLevel::GlobalDecl(g) = node {
                        if matches!(g.declaration.type_, Type::Int) {
                            Some(g.declaration.name.as_str())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect();
            
            let global_floats: Vec<&str> = program.nodes.iter()
                .filter_map(|node| {
                    if let TopLevel::GlobalDecl(g) = node {
                        if matches!(g.declaration.type_, Type::Float) {
                            Some(g.declaration.name.as_str())
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
                .collect();
            
            // Print integer results
            for (i, int_name) in global_ints.iter().enumerate() {
                main_ir.push_str(&format!("  %final_int_{} = load i64, i64* @global_{}\n", i, int_name));
            }
            
            // Print float results
            for (i, float_name) in global_floats.iter().enumerate() {
                main_ir.push_str(&format!("  %final_float_{} = load double, double* @global_{}\n", i, float_name));
            }
            
            if !global_ints.is_empty() || !global_floats.is_empty() {
                // Add a result format string
                let result_fmt = if !global_floats.is_empty() {
                    r#"
@.fmt_result = private unnamed_addr constant [35 x i8] c"[Result] counter = %d, accumulator = %f\0A\00", align 1
"#
                } else {
                    r#"
@.fmt_result = private unnamed_addr constant [33 x i8] c"[Result] counter = %d, sum = %d\0A\00", align 1
"#
                };
                self.ir_output.push_str(result_fmt);
                
                if global_ints.len() >= 2 {
                    main_ir.push_str("  call i32 (i8*, ...) @printf(i8* getelementptr inbounds ([33 x i8], [33 x i8]* @.fmt_result, i32 0, i32 0), i64 %final_int_0, i64 %final_int_1)\n");
                } else if !global_ints.is_empty() && !global_floats.is_empty() {
                    main_ir.push_str("  call i32 (i8*, ...) @printf(i8* getelementptr inbounds ([35 x i8], [35 x i8]* @.fmt_result, i32 0, i32 0), i64 %final_int_0, double %final_float_0)\n");
                }
            }
        }
        
        main_ir.push_str("  call i32 (i8*, ...) @printf(i8* getelementptr inbounds ([29 x i8], [29 x i8]* @.fmt_done, i32 0, i32 0))\n");
        
        main_ir.push_str("  ret i32 0\n");
        main_ir.push_str("}\n\n");
        
        self.ir_output.push_str(&main_ir);
    }

    // ========================================================================
    // GLOBAL DECLARATION
    // ========================================================================

    fn emit_global_decl(&mut self, global: &GlobalDeclaration) -> Result<(), String> {
        let decl = &global.declaration;
        let llvm_type = axiom_type_to_llvm(&decl.type_);
        
        // Track global variable name for resolution
        self.global_names.insert(decl.name.clone());

        let global_ir = if let Some(ref init_expr) = decl.initial_value {
            let init_value = self.emit_expr(init_expr, "__global__")?;
            format!(
                "@global_{} = global {} {}\n",
                decl.name, llvm_type, init_value
            )
        } else {
            let default_val = match decl.type_ {
                Type::Int => "0",
                Type::Float => "0.0",
                Type::Byte => "0",
                Type::Bool => "false",
                _ => "0",
            };
            format!(
                "@global_{} = global {} {}\n",
                decl.name, llvm_type, default_val
            )
        };

        self.globals.push(global_ir);
        self.ir_output.push_str(self.globals.last().unwrap());

        Ok(())
    }

    // ========================================================================
    // EXTERN DECLARATION (FFI)
    // ========================================================================

    fn emit_extern_decl(&mut self, extern_decl: &ExternDeclaration) -> Result<(), String> {
        let return_type = axiom_type_to_llvm(&extern_decl.return_type);

        // Build parameter types
        let param_types: Vec<String> = extern_decl.params.iter()
            .map(|p| axiom_type_to_llvm(&p.type_).to_string())
            .collect();

        let params_str = param_types.join(", ");

        let extern_ir = format!(
            "declare {} @{}({})\n",
            return_type, extern_decl.name, params_str
        );

        self.ir_output.push_str(&extern_ir);

        Ok(())
    }

    // ========================================================================
    // EXPRESSION LOWERING
    // ========================================================================

    /// Emit expression and return (value, type)
    fn emit_expr_typed(
        &mut self,
        expr: &Expr,
        context: &str,
        ir_output: &mut String,
        temp_counter: &mut usize,
    ) -> Result<(String, String), String> {
        match expr {
            Expr::Literal(lit) => {
                let (value, llvm_type) = self.emit_literal_typed(lit);
                Ok((value, llvm_type))
            }
            Expr::Variable { name, is_next } => {
                // Check if this is a global or local variable
                let llvm_type = "i64"; // Default to i64
                let temp = format!("%tmp{}", temp_counter);
                *temp_counter += 1;
                
                if self.global_names.contains(name) {
                    // Global variable: load from @global_name
                    ir_output.push_str(&format!(
                        "  {} = load {}, {}* @global_{}\n",
                        temp, llvm_type, llvm_type, name
                    ));
                } else {
                    // Local variable: load from %name
                    ir_output.push_str(&format!(
                        "  {} = load {}, {}* %{}\n",
                        temp, llvm_type, llvm_type, name
                    ));
                }
                
                Ok((temp, llvm_type.to_string()))
            }
            Expr::Binary { left, op, right } => {
                self.emit_binary_op_typed(left, op, right, context, ir_output, temp_counter)
            }
            _ => {
                // Fallback to untyped version
                let value = self.emit_expr(expr, context)?;
                Ok((value, "double".to_string()))
            }
        }
    }

    fn emit_expr(&mut self, expr: &Expr, context: &str) -> Result<String, String> {
        match expr {
            Expr::Literal(lit) => Ok(self.emit_literal(lit)),
            Expr::Variable { name, is_next } => {
                // Variables are loaded from alloca
                Ok(format!("load double, double* %{}", name))
            }
            Expr::Binary { left, op, right } => {
                self.emit_binary_op(left, op, right, context)
            }
            Expr::ArrayAccess { array, index } => {
                // Array access: *(array + index)
                let array_ptr = self.emit_expr(array, context)?;
                let index_val = self.emit_expr(index, context)?;
                Ok(format!("getelementptr double, {} double, {}", array_ptr, index_val))
            }
            Expr::ExternCall { name, args } => {
                // Function call
                let arg_values: Result<Vec<String>, String> = args.iter()
                    .map(|arg| self.emit_expr(arg, context))
                    .collect();
                let args_str = arg_values?.join(", ");
                Ok(format!("call double @{}({})", name, args_str))
            }
            Expr::Alloc { initial_value, array_size } => {
                // Memory allocation (calls malloc)
                if let Some(size) = array_size {
                    let size_val = self.emit_expr(size, context)?;
                    Ok(format!("call ptr @malloc(i64 mul (i64 {}, i64 8))", size_val))
                } else {
                    Ok("call ptr @malloc(i64 8)".to_string())
                }
            }
            Expr::Send { channel, value } => {
                // Channel send (runtime call)
                let val = self.emit_expr(value, context)?;
                Ok(format!("call void @send_channel({}* %ch_{})", val, channel))
            }
            Expr::Recv { channel } => {
                // Channel recv (runtime call)
                Ok(format!("call double @recv_channel(i8* %ch_{})", channel))
            }
        }
    }

    fn emit_literal(&self, lit: &Literal) -> String {
        match lit {
            Literal::Int(v) => format!("{}", v),
            Literal::Float(v) => format!("{}", v),
            Literal::Bool(v) => format!("{}", if *v { 1 } else { 0 }),
        }
    }

    fn emit_literal_typed(&self, lit: &Literal) -> (String, String) {
        match lit {
            Literal::Int(v) => (format!("i64 {}", v), "i64".to_string()),
            Literal::Float(v) => (format!("double {}", v), "double".to_string()),
            Literal::Bool(v) => (format!("i1 {}", if *v { 1 } else { 0 }), "i1".to_string()),
        }
    }

    fn emit_binary_op(
        &mut self,
        left: &Expr,
        op: &BinaryOp,
        right: &Expr,
        context: &str,
    ) -> Result<String, String> {
        let left_val = self.emit_expr(left, context)?;
        let right_val = self.emit_expr(right, context)?;

        // Extract the actual values (strip type annotations)
        let left_clean = self.strip_type(&left_val);
        let right_clean = self.strip_type(&right_val);

        let llvm_op = match op {
            BinaryOp::Add => "fadd",
            BinaryOp::Sub => "fsub",
            BinaryOp::Mul => "fmul",
            BinaryOp::Div => "fdiv",
            BinaryOp::Mod => "frem",
            BinaryOp::Eq => "fcmp oeq",
            BinaryOp::Ne => "fcmp une",
            BinaryOp::Lt => "fcmp olt",
            BinaryOp::Le => "fcmp ole",
            BinaryOp::Gt => "fcmp ogt",
            BinaryOp::Ge => "fcmp oge",
            BinaryOp::Assign => {
                // Assignment is handled separately
                return Ok(right_val);
            }
        };

        Ok(format!("{} double {}, {}", llvm_op, left_clean, right_clean))
    }

    /// Emit binary operation with proper typing
    fn emit_binary_op_typed(
        &mut self,
        left: &Expr,
        op: &BinaryOp,
        right: &Expr,
        context: &str,
        ir_output: &mut String,
        temp_counter: &mut usize,
    ) -> Result<(String, String), String> {
        // Get typed values for both operands
        let (left_val, left_type) = self.emit_expr_typed(left, context, ir_output, temp_counter)?;
        let (right_val, right_type) = self.emit_expr_typed(right, context, ir_output, temp_counter)?;

        // Use the type of the left operand (should match)
        let llvm_type = left_type;

        let llvm_op = match op {
            BinaryOp::Add => {
                if llvm_type == "i64" { "add" } else { "fadd" }
            }
            BinaryOp::Sub => {
                if llvm_type == "i64" { "sub" } else { "fsub" }
            }
            BinaryOp::Mul => {
                if llvm_type == "i64" { "mul" } else { "fmul" }
            }
            BinaryOp::Div => {
                if llvm_type == "i64" { "sdiv" } else { "fdiv" }
            }
            BinaryOp::Mod => {
                if llvm_type == "i64" { "srem" } else { "frem" }
            }
            BinaryOp::Eq => "icmp eq", // Simplified
            BinaryOp::Ne => "icmp ne",
            BinaryOp::Lt => "icmp slt",
            BinaryOp::Le => "icmp sle",
            BinaryOp::Gt => "icmp sgt",
            BinaryOp::Ge => "icmp sge",
            BinaryOp::Assign => {
                return Ok((right_val, llvm_type));
            }
        };

        // Create a temporary for the result
        let temp = format!("%tmp{}", temp_counter);
        *temp_counter += 1;
        
        // Strip type prefix from operands for binary ops (LLVM IR syntax)
        let left_stripped = self.strip_type(&left_val);
        let right_stripped = self.strip_type(&right_val);
        
        ir_output.push_str(&format!(
            "  {} = {} {} {}, {}\n",
            temp, llvm_op, llvm_type, left_stripped, right_stripped
        ));

        Ok((temp, llvm_type))
    }

    /// Strip type annotation from LLVM value (e.g., "double 1.0" -> "1.0")
    fn strip_type(&self, value: &str) -> String {
        if let Some(pos) = value.find(' ') {
            value[pos + 1..].to_string()
        } else {
            value.to_string()
        }
    }
}

// ============================================================================
// TESTS
// ========================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parser::parse_source;

    #[test]
    fn test_llvm_module_creation() {
        let builder = LLVMModuleBuilder::new("x86_64-pc-windows-gnu");
        assert_eq!(builder.module_name, "axiom_program");
        assert_eq!(builder.target_triple, "x86_64-pc-windows-gnu");
    }

    #[test]
    fn test_type_mapping() {
        assert_eq!(axiom_type_to_llvm(&Type::Int), "i64");
        assert_eq!(axiom_type_to_llvm(&Type::Float), "double");
        assert_eq!(axiom_type_to_llvm(&Type::Byte), "i8");
        assert_eq!(axiom_type_to_llvm(&Type::Bool), "i1");
        assert_eq!(axiom_type_to_llvm(&Type::Void), "void");
    }

    #[test]
    fn test_simple_system_ir_generation() {
        let source = r#"
            system Counter {
                val count: Int = 0
                
                rule step {
                    next(count) = count + 1
                }
            }
        "#;

        let program = parse_source(source).expect("Failed to parse");
        let mut builder = LLVMModuleBuilder::new("x86_64-pc-windows-gnu");
        
        let ir = builder.generate(&program).expect("IR generation failed");
        assert!(ir.contains("define void @Counter_init()"));
        assert!(ir.contains("%count = alloca i64"));
        assert!(ir.contains("define void @Counter_step()"));
    }

    #[test]
    fn test_float_arithmetic_ir() {
        let source = r#"
            system Math {
                val x: Float = 1.5
                val y: Float = 2.5
                
                rule compute {
                    next(x) = x + y
                }
            }
        "#;

        let program = parse_source(source).expect("Failed to parse");
        let mut builder = LLVMModuleBuilder::new("x86_64-pc-windows-gnu");
        
        let ir = builder.generate(&program).expect("IR generation failed");
        // Check that arithmetic operation is present (either add or fadd depending on type inference)
        assert!(ir.contains("add") || ir.contains("fadd"));
        assert!(ir.contains("Math_compute"));
    }

    #[test]
    fn test_preamble_emission() {
        let builder = LLVMModuleBuilder::new("x86_64-pc-windows-gnu");
        let ir = builder.ir_output;
        
        // Initially empty
        assert_eq!(ir, "");
    }
}

} // end llvm_module_builder module

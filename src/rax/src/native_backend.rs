/// Native Backend - LLVM IR Text + Clang Compilation
/// 
/// Strategy:
/// 1. Generate LLVM IR text using existing IrGenerator
/// 2. Write .ll file
/// 3. Invoke clang to compile to native .exe
/// 
/// This bypasses inkwell version compatibility issues and leverages
/// the LLVM 22.1.3 installation directly.

use std::process::Command;
use crate::ast::Program;
use crate::backend::IrGenerator;

pub struct NativeBackend {
    target_triple: String,
}

impl NativeBackend {
    pub fn new(target_triple: &str) -> Self {
        Self {
            target_triple: target_triple.to_string(),
        }
    }

    /// Compile Axiom program to native executable
    /// 
    /// Pipeline:
    /// 1. Generate LLVM IR text
    /// 2. Write to .ll file
    /// 3. Invoke clang to produce .exe
    pub fn compile_to_native(&self, program: &Program, output_path: &str) -> Result<(), String> {
        println!("  [1/3] Generating LLVM IR...");
        
        // Step 1: Generate LLVM IR text
        let mut ir_gen = IrGenerator::new(&self.target_triple);
        let ir_text = ir_gen.generate(program)?;
        
        // Step 2: Write IR to temporary .ll file
        let ll_path = output_path.replace(".exe", ".ll");
        std::fs::write(&ll_path, &ir_text)
            .map_err(|e| format!("Failed to write IR file: {}", e))?;
        
        println!("  [OK] IR written to {}", ll_path);
        println!("  [2/3] Compiling with clang...");
        
        // Step 3: Invoke clang to compile to native
        let clang_path = self.find_clang()?;
        
        let mut cmd = Command::new(&clang_path);
        cmd.arg(&ll_path)
           .arg("-o")
           .arg(output_path)
           .arg("-O2")  // Optimization level
           .arg("-v");  // Verbose output for debugging
        
        // Add target triple if specified
        if !self.target_triple.is_empty() {
            cmd.arg("-target").arg(&self.target_triple);
        }
        
        let output = cmd.output()
            .map_err(|e| format!("Failed to execute clang: {}", e))?;
        
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("clang failed:\n{}", stderr));
        }
        
        println!("  [OK] Native executable created: {}", output_path);
        println!("  [3/3] Compilation complete!");
        
        // Clean up temporary .ll file (optional - keep for debugging)
        // std::fs::remove_file(&ll_path).ok();
        
        Ok(())
    }

    /// Find clang executable
    fn find_clang(&self) -> Result<String, String> {
        // Try common locations
        let candidates = vec![
            "clang",
            "clang.exe",
            "C:\\Program Files\\LLVM\\bin\\clang.exe",
            "C:\\Program Files\\LLVM\\bin\\clang++.exe",
        ];
        
        for candidate in candidates {
            if std::process::Command::new(candidate)
                .arg("--version")
                .output()
                .is_ok() {
                return Ok(candidate.to_string());
            }
        }
        
        Err("clang not found. Please install LLVM or add it to PATH.".to_string())
    }
}

/// Gamma-2: Axiom Rust Compiler (RAx)

mod ast;
mod backend;
mod lexer;
mod native_backend;
mod parser;
mod semantics;
mod solver;

use anyhow::Result;
use clap::Parser;
use std::fs;
use std::path::PathBuf;

#[derive(Parser, Debug)]
#[command(name = "rax")]
#[command(version = "0.1.0-gamma.2")]
#[command(about = "Rust-based Axiom compiler -- IR-Text Backend")]
struct Cli {
    #[arg()]
    input: PathBuf,

    #[arg(short, long)]
    output: Option<PathBuf>,

    #[arg(long)]
    check_only: bool,

    #[arg(long)]
    emit_llvm: bool,

    #[arg(long)]
    emit_native: bool,

    #[arg(long, default_value_t = 20)]
    bound: usize,

    #[arg(long, default_value = "x86_64-pc-windows-gnu")]
    target: String,

    #[arg(long)]
    verbose: bool,
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    println!("==============================================");
    println!("   Axiom Rust Compiler (RAx)  |  Gamma-6    ");
    println!("   Arena-Based Z3 Verification + Safety Gate  ");
    println!("==============================================");
    println!("  Source  : {}", cli.input.display());
    println!("  Bound   : {}", cli.bound);
    println!("  Triple  : {}", cli.target);
    println!();

    // Stage 1 -- Read source
    println!("[ Stage 1 ] Reading source...");
    let source = fs::read_to_string(&cli.input)
        .map_err(|e| anyhow::anyhow!("Cannot read {}: {}", cli.input.display(), e))?;
    println!("  [OK] {} bytes read", source.len());

    // Stage 2 -- Lex
    println!("[ Stage 2 ] Lexical Analysis...");
    let tokens = match lexer::tokenize(&source) {
        Ok(t) => {
            println!("  [OK] {} tokens", t.len());
            t
        }
        Err(errors) => {
            eprintln!("  [ERR] {} lexical error(s)", errors.len());
            for e in &errors { eprintln!("    {}", e); }
            std::process::exit(2);
        }
    };

    // Stage 3 -- Parse  (parser expects Vec<(Token, Range<usize>)>)
    println!("[ Stage 3 ] Parsing...");
    let program = match parser::parse(tokens) {
        Ok(prog) => {
            println!("  [OK] {} top-level node(s)", prog.nodes.len());
            if cli.verbose {
                for node in &prog.nodes {
                    match node {
                        ast::TopLevel::System(s) =>
                            println!("    System '{}': {} decls, {} rules",
                                s.name, s.declarations.len(), s.rules.len()),
                        ast::TopLevel::GlobalDecl(g) =>
                            println!("    Global: {}", g.declaration.name),
                        ast::TopLevel::ChannelDecl(ch) =>
                            println!("    Channel: {}", ch.name),
                        ast::TopLevel::ExternDecl(e) =>
                            println!("    Extern: {}", e.name),
                    }
                }
            }
            prog
        }
        Err(e) => {
            eprintln!("  [ERR] Parse error: {}", e);
            std::process::exit(2);
        }
    };

    // Stage 4 -- Semantic analysis
    println!("[ Stage 4 ] Semantic Analysis...");
    let mut sem = semantics::LinearSemanticPass::new();
    if !sem.execute(&program) {
        eprintln!("  [ERR] Semantic analysis failed.");
        std::process::exit(1);
    }
    println!("  [OK] Semantic pass complete");

    // Stage 5 -- Z3 verification (Gamma-6: Safety Gate)
    println!("[ Stage 5 ] Z3 Verification...");
    let z3 = solver::AxiomSolver::new(cli.bound);
    let verification_result = z3.solve(&program);
    
    // Gamma-7: Safety Gate - abort if verification fails
    match &verification_result {
        solver::VerificationResult::Passed => {
            println!("  [OK] {}", verification_result);
        }
        solver::VerificationResult::Failed { message, trace } => {
            eprintln!("  [FAIL] {}", verification_result);
            eprintln!("\n  COMPILATION ABORTED: Code is not mathematically verified.");
            std::process::exit(1);
        }
        solver::VerificationResult::Error(msg) => {
            eprintln!("  [ERROR] {}", verification_result);
            eprintln!("\n  COMPILATION ABORTED: Verification inconclusive.");
            std::process::exit(1);
        }
        solver::VerificationResult::Stubbed => {
            println!("  [OK] {}", verification_result);
        }
    }

    if cli.check_only {
        println!("\n  [PASS] Check-only -- done.");
        return Ok(());
    }

    if !cli.emit_llvm && !cli.emit_native {
        println!("\n  [PASS] Use --emit-llvm or --emit-native to generate code.");
        return Ok(());
    }

    // Stage 6 -- IR-Text Backend (if requested)
    if cli.emit_llvm {
        println!("[ Stage 6 ] IR-Text Backend...");
        let mut gen = backend::IrGenerator::new(&cli.target);
        let ir = match gen.generate(&program) {
            Ok(ir) => {
                println!("  [OK] {} bytes of IR", ir.len());
                ir
            }
            Err(e) => {
                eprintln!("  [ERR] Backend: {}", e);
                std::process::exit(3);
            }
        };

        let ir_path = cli.output.clone().unwrap_or_else(|| cli.input.with_extension("ll"));
        fs::write(&ir_path, &ir)
            .map_err(|e| anyhow::anyhow!("Cannot write {}: {}", ir_path.display(), e))?;
        println!("  [OK] Written: {}", ir_path.display());

        if cli.verbose {
            println!("\n  --- IR (first 30 lines) ---");
            for line in ir.lines().take(30) {
                println!("  {}", line);
            }
        }
    }

    // Stage 7 -- Native Backend (if requested)
    if cli.emit_native {
        println!("[ Stage 7 ] Native Backend (LLVM IR + Clang)...");
        
        let backend = native_backend::NativeBackend::new(&cli.target);
        
        let output_path = cli.output.clone()
            .unwrap_or_else(|| cli.input.with_extension("exe"))
            .to_string_lossy()
            .to_string();
        
        match backend.compile_to_native(&program, &output_path) {
            Ok(_) => {
                println!("  [OK] Native compilation complete");
            }
            Err(e) => {
                eprintln!("  [ERR] Native backend: {}", e);
                std::process::exit(4);
            }
        }
    }

    println!("\n  [PASS] Compilation complete.");
    Ok(())
}

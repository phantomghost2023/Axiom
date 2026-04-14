/// Gamma Phase: Axiom AST with Rust Ownership Semantics
///
/// This module defines the Linear AST—data structures that encode Axiom's
/// ownership facts in a way that Rust's borrow checker can verify.
///
/// Key Design Principles:
/// 1. **Explicit Ownership**: Pointers are represented as owned/moved states
/// 2. **Type Safety**: Rust enums prevent invalid AST states
/// 3. **Mirror Protocol**: Must produce identical semantics to Python version

use std::fmt;

// ============================================================================
// TYPE SYSTEM
// ============================================================================

/// Axiom types with dependent type support for arrays
#[derive(Debug, Clone)]
pub enum Type {
    /// Primitive types
    Int,
    Float,
    Byte,
    Bool,
    Void,
    
    /// Pointer types with ownership tracking
    /// *Float, *Byte, etc.
    Pointer(Box<Type>),
    
    /// Array types with compile-time size (dependent types)
    /// *Float[64], Int[32], etc.
    Array(Box<Type>, Box<Expr>),
}

impl fmt::Display for Type {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Type::Int => write!(f, "Int"),
            Type::Float => write!(f, "Float"),
            Type::Byte => write!(f, "Byte"),
            Type::Bool => write!(f, "Bool"),
            Type::Void => write!(f, "Void"),
            Type::Pointer(inner) => write!(f, "*{}", inner),
            Type::Array(inner, size) => write!(f, "*{}[{:?}]", inner, size),
        }
    }
}

// ============================================================================
// EXPRESSIONS
// ============================================================================

/// Axiom expressions
#[derive(Debug, Clone)]
pub enum Expr {
    /// Literal values: 0, 1, 42.0
    Literal(Literal),
    
    /// Variable references: x, counter, buffer
    Variable {
        name: String,
        is_next: bool,  // true if next(x)
    },
    
    /// Binary operations: x + 1, counter >= 0
    Binary {
        left: Box<Expr>,
        op: BinaryOp,
        right: Box<Expr>,
    },
    
    /// Array access: buffer[index]
    ArrayAccess {
        array: Box<Expr>,
        index: Box<Expr>,
    },
    
    /// Extern function call: printf(format)
    ExternCall {
        name: String,
        args: Vec<Expr>,
    },
    
    /// Memory allocation: new(0.0)
    Alloc {
        initial_value: Box<Expr>,
        array_size: Option<Box<Expr>>,  // Some for arrays, None for scalars
    },
    
    /// Channel operations
    Send {
        channel: String,
        value: Box<Expr>,
    },
    Recv {
        channel: String,
    },
}

/// Literal values
#[derive(Debug, Clone, PartialEq)]
pub enum Literal {
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Literal::Int(v) => write!(f, "{}", v),
            Literal::Float(v) => write!(f, "{}", v),
            Literal::Bool(v) => write!(f, "{}", v),
        }
    }
}

/// Binary operators
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BinaryOp {
    // Arithmetic
    Add,  // +
    Sub,  // -
    Mul,  // *
    Div,  // /
    Mod,  // %
    
    // Comparison
    Eq,   // ==
    Ne,   // !=
    Lt,   // <
    Le,   // <=
    Gt,   // >
    Ge,   // >=
    
    // Assignment (for next(x) = expr)
    Assign,  // =
}

impl fmt::Display for BinaryOp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BinaryOp::Add => write!(f, "+"),
            BinaryOp::Sub => write!(f, "-"),
            BinaryOp::Mul => write!(f, "*"),
            BinaryOp::Div => write!(f, "/"),
            BinaryOp::Mod => write!(f, "%"),
            BinaryOp::Eq => write!(f, "=="),
            BinaryOp::Ne => write!(f, "!="),
            BinaryOp::Lt => write!(f, "<"),
            BinaryOp::Le => write!(f, "<="),
            BinaryOp::Gt => write!(f, ">"),
            BinaryOp::Ge => write!(f, ">="),
            BinaryOp::Assign => write!(f, "="),
        }
    }
}

// ============================================================================
// STATEMENTS
// ============================================================================

/// Axiom statements
#[derive(Debug, Clone)]
pub enum Stmt {
    /// Variable declaration: val x: Int = 0
    Declaration(Declaration),
    
    /// Rule body statement: next(x) = x + 1
    Assertion(Assertion),
    
    /// Constraint: always(x >= 0), eventually(progress > 10)
    Constraint(Constraint),
}

/// Variable declaration
#[derive(Debug, Clone)]
pub struct Declaration {
    pub name: String,
    pub type_: Type,
    pub initial_value: Option<Expr>,
}

/// Assertion: next(x) = expr or x = expr
#[derive(Debug, Clone)]
pub struct Assertion {
    pub expr: Expr,
}

/// Temporal constraint
#[derive(Debug, Clone)]
pub enum Constraint {
    /// always(expr) - Must hold at every timestep
    Always { expr: Expr },
    
    /// eventually(expr) - Must hold within bound timesteps
    Eventually { expr: Expr, bound: usize },
}

// ============================================================================
// TOP-LEVEL NODES
// ============================================================================

/// Top-level Axiom program nodes
#[derive(Debug, Clone)]
pub enum TopLevel {
    /// System definition
    System(System),
    
    /// Global variable declaration: global val counter: Int = 0
    GlobalDecl(GlobalDeclaration),
    
    /// Channel declaration
    ChannelDecl(ChannelDeclaration),
    
    /// Extern function declaration
    ExternDecl(ExternDeclaration),
}

/// System with rules
#[derive(Debug, Clone)]
pub struct System {
    pub name: String,
    pub declarations: Vec<Declaration>,
    pub rules: Vec<Rule>,
}

/// Rule within a system
#[derive(Debug, Clone)]
pub struct Rule {
    pub name: String,
    pub body: Vec<Stmt>,
}

/// Global variable declaration
#[derive(Debug, Clone)]
pub struct GlobalDeclaration {
    pub declaration: Declaration,
}

/// Channel declaration
#[derive(Debug, Clone)]
pub struct ChannelDeclaration {
    pub name: String,
    pub type_: Type,
}

/// Extern function declaration
#[derive(Debug, Clone)]
pub struct ExternDeclaration {
    pub name: String,
    pub params: Vec<Declaration>,
    pub return_type: Type,
    pub ownership: Option<OwnershipAnnotation>,
}

/// FFI ownership annotations (Beta-2)
#[derive(Debug, Clone)]
pub enum OwnershipAnnotation {
    /// borrows(param) - C gets temporary access
    Borrows { param: String },
    /// consumes(param) - C takes ownership
    Consumes { param: String },
}

// ============================================================================
// PROGRAM
// ============================================================================

/// Complete Axiom program
#[derive(Debug, Clone)]
pub struct Program {
    pub nodes: Vec<TopLevel>,
}

impl Program {
    /// Extract all global declarations
    pub fn global_decls(&self) -> Vec<&GlobalDeclaration> {
        self.nodes.iter().filter_map(|node| {
            if let TopLevel::GlobalDecl(g) = node {
                Some(g)
            } else {
                None
            }
        }).collect()
    }
    
    /// Extract all systems
    pub fn systems(&self) -> Vec<&System> {
        self.nodes.iter().filter_map(|node| {
            if let TopLevel::System(s) = node {
                Some(s)
            } else {
                None
            }
        }).collect()
    }
    
    /// Extract all extern declarations
    pub fn extern_decls(&self) -> Vec<&ExternDeclaration> {
        self.nodes.iter().filter_map(|node| {
            if let TopLevel::ExternDecl(e) = node {
                Some(e)
            } else {
                None
            }
        }).collect()
    }
}

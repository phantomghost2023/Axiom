/// Gamma Phase: Axiom Lexer using Logos
///
/// Blazing-fast tokenization with automatic regex-based pattern matching.
/// This replaces the Lark lexer from the Python version.

use logos::Logos;

#[derive(Logos, Debug, Clone, PartialEq, Eq, Hash)]
#[logos(skip r"[ \t\n\r\f]+")]  // Skip whitespace
#[logos(error = LexError)]
pub enum Token {
    // ========================================================================
    // Keywords
    // ========================================================================
    
    #[token("system")]
    System,
    
    #[token("rule")]
    Rule,
    
    #[token("val")]
    Val,
    
    #[token("next")]
    Next,
    
    #[token("global")]
    Global,
    
    #[token("always")]
    Always,
    
    #[token("eventually")]
    Eventually,
    
    #[token("assert")]
    Assert,
    
    #[token("limit")]
    Limit,
    
    #[token("extern")]
    Extern,
    
    #[token("void")]
    Void,
    
    #[token("new")]
    New,
    
    #[token("Int")]
    TypeInt,
    
    #[token("Float")]
    TypeFloat,
    
    #[token("Byte")]
    TypeByte,
    
    #[token("Bool")]
    TypeBool,
    
    // ========================================================================
    // Punctuation
    // ========================================================================
    
    #[token("{")]
    LBrace,
    
    #[token("}")]
    RBrace,
    
    #[token("(")]
    LParen,
    
    #[token(")")]
    RParen,
    
    #[token("[")]
    LBracket,
    
    #[token("]")]
    RBracket,
    
    #[token(":")]
    Colon,
    
    #[token(",")]
    Comma,
    
    #[token("=")]
    Assign,
    
    #[token("==")]
    Eq,
    
    #[token("!=")]
    Ne,
    
    #[token("<")]
    Lt,
    
    #[token("<=")]
    Le,
    
    #[token(">")]
    Gt,
    
    #[token(">=")]
    Ge,
    
    #[token("+")]
    Plus,
    
    #[token("-")]
    Minus,
    
    #[token("*")]
    Star,
    
    #[token("/")]
    Slash,
    
    #[token("%")]
    Percent,
    
    #[token(".")]
    Dot,
    
    // ========================================================================
    // Literals and Identifiers
    // ========================================================================
    
    /// Integer literal: 0, 1, 42
    #[regex(r"[0-9]+", |lex| lex.slice().parse::<i64>().unwrap())]
    IntLiteral(i64),
    
    /// Float literal: 0.0, 3.14, 1e-5 (stored as string for Eq/Hash)
    #[regex(r"[0-9]+\.[0-9]+([eE][+-]?[0-9]+)?", |lex| lex.slice().to_string())]
    FloatLiteral(String),
    
    /// Boolean literals
    #[token("true")]
    True,
    
    #[token("false")]
    False,
    
    /// Identifiers: x, counter, buffer
    #[regex(r"[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string())]
    Ident(String),
    
    // ========================================================================
    // Comments
    // ========================================================================
    
    /// Single-line comments: // comment
    #[regex(r"//[^\n]*", logos::skip)]
    Comment,
}

/// Lexer error type
#[derive(Debug, Clone, PartialEq, Default)]
pub enum LexError {
    #[default]
    InvalidToken,
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LexError::InvalidToken => write!(f, "Invalid token"),
        }
    }
}

impl std::error::Error for LexError {}

// ============================================================================
// LEXER INTERFACE
// ============================================================================

/// Tokenize source code and return a vector of tokens with span information
pub fn tokenize(source: &str) -> Result<Vec<(Token, std::ops::Range<usize>)>, Vec<LexError>> {
    let lexer = Token::lexer(source);
    let mut tokens = Vec::new();
    let mut errors = Vec::new();
    
    for (result, span) in lexer.spanned() {
        match result {
            Ok(token) => {
                tokens.push((token, span));
            }
            Err(_) => {
                errors.push(LexError::InvalidToken);
            }
        }
    }
    
    if errors.is_empty() {
        Ok(tokens)
    } else {
        Err(errors)
    }
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    
    #[test]
    fn test_simple_declaration() {
        let source = "val x: Int = 0";
        let tokens = tokenize(source).unwrap();
        
        assert_eq!(tokens[0].0, Token::Val);
        assert_eq!(tokens[1].0, Token::Ident("x".to_string()));
        assert_eq!(tokens[2].0, Token::Colon);
        assert_eq!(tokens[3].0, Token::TypeInt);
        assert_eq!(tokens[4].0, Token::Assign);
        assert_eq!(tokens[5].0, Token::IntLiteral(0));
    }
    
    #[test]
    fn test_global_declaration() {
        let source = "global val counter: Int = 0";
        let tokens = tokenize(source).unwrap();
        
        assert_eq!(tokens[0].0, Token::Global);
        assert_eq!(tokens[1].0, Token::Val);
        assert_eq!(tokens[2].0, Token::Ident("counter".to_string()));
        assert_eq!(tokens[3].0, Token::Colon);
        assert_eq!(tokens[4].0, Token::TypeInt);
        assert_eq!(tokens[5].0, Token::Assign);
        assert_eq!(tokens[6].0, Token::IntLiteral(0));
    }
    
    #[test]
    fn test_next_assignment() {
        let source = "next(x) = x + 1";
        let tokens = tokenize(source).unwrap();
        
        assert_eq!(tokens[0].0, Token::Next);
        assert_eq!(tokens[1].0, Token::LParen);
        assert_eq!(tokens[2].0, Token::Ident("x".to_string()));
        assert_eq!(tokens[3].0, Token::RParen);
        assert_eq!(tokens[4].0, Token::Assign);
        assert_eq!(tokens[5].0, Token::Ident("x".to_string()));
        assert_eq!(tokens[6].0, Token::Plus);
        assert_eq!(tokens[7].0, Token::IntLiteral(1));
    }
    
    #[test]
    fn test_comments_skipped() {
        let source = "// This is a comment\nval x: Int = 0";
        let tokens = tokenize(source).unwrap();
        
        // Comment should be skipped, first token should be Val
        assert_eq!(tokens[0].0, Token::Val);
    }
}

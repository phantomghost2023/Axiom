/// Gamma-2: Axiom Parser (Manual Recursive Descent)
///
/// Handles the full .ax grammar:
///   top-level: system, global, channel, extern, always, eventually
///   system body: val (with optional init), rule, always, eventually
///   rule body: next(x)=expr, val, send, recv, always, eventually
///   expressions: literals, variables, binary ops, new(), array access, extern calls

use crate::ast::*;
use crate::lexer::Token;

// ============================================================================
// PARSER STATE
// ============================================================================

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn peek2(&self) -> Option<&Token> {
        self.tokens.get(self.pos + 1)
    }

    fn advance(&mut self) -> Option<Token> {
        if self.pos < self.tokens.len() {
            let t = self.tokens[self.pos].clone();
            self.pos += 1;
            Some(t)
        } else {
            None
        }
    }

    fn expect(&mut self, expected: &Token) -> Result<Token, String> {
        match self.peek() {
            Some(t) if t == expected => Ok(self.advance().unwrap()),
            Some(t) => Err(format!("Expected {:?}, found {:?}", expected, t)),
            None    => Err(format!("Expected {:?}, found EOF", expected)),
        }
    }

    // ========================================================================
    // TOP-LEVEL PROGRAM
    // ========================================================================

    pub fn parse_program(&mut self) -> Result<Program, String> {
        let mut nodes = Vec::new();
        while !self.is_eof() {
            nodes.push(self.parse_top_level()?);
        }
        Ok(Program { nodes })
    }

    fn parse_top_level(&mut self) -> Result<TopLevel, String> {
        match self.peek() {
            Some(Token::System)     => self.parse_system().map(TopLevel::System),
            Some(Token::Global)     => self.parse_global(),
            Some(Token::Extern)     => self.parse_extern().map(TopLevel::ExternDecl),
            Some(Token::Always)     => {
                let c = self.parse_temporal_constraint()?;
                // Top-level always/eventually: wrap in a stub system so solver sees it
                Ok(TopLevel::System(System {
                    name: "__constraint__".to_string(),
                    declarations: vec![],
                    rules: vec![Rule {
                        name: "constraint".to_string(),
                        body: vec![Stmt::Constraint(c)],
                    }],
                }))
            }
            Some(Token::Eventually) => {
                let c = self.parse_temporal_constraint()?;
                Ok(TopLevel::System(System {
                    name: "__constraint__".to_string(),
                    declarations: vec![],
                    rules: vec![Rule {
                        name: "constraint".to_string(),
                        body: vec![Stmt::Constraint(c)],
                    }],
                }))
            }
            // "channel" is lexed as Ident("channel") — not a keyword token
            Some(Token::Ident(s)) if s == "channel" => {
                self.parse_channel_decl().map(TopLevel::ChannelDecl)
            }
            // Bare val at top-level (shorthand for global val)
            Some(Token::Val) => {
                let decl = self.parse_declaration()?;
                Ok(TopLevel::GlobalDecl(GlobalDeclaration { declaration: decl }))
            }
            // Bare assert/limit at top-level (shorthand)
            Some(Token::Assert) | Some(Token::Limit) => {
                let keyword = match self.advance() {
                    Some(Token::Assert) => "assert",
                    Some(Token::Limit) => "limit",
                    _ => unreachable!(),
                };
                // Parse as expression, wrap in constraint
                let expr = self.parse_expr()?;
                let constraint = if keyword == "limit" {
                    Constraint::Always { expr }  // limit is treated as always for now
                } else {
                    Constraint::Always { expr }
                };
                Ok(TopLevel::System(System {
                    name: "__global__".to_string(),
                    declarations: vec![],
                    rules: vec![Rule {
                        name: "global".to_string(),
                        body: vec![Stmt::Constraint(constraint)],
                    }],
                }))
            }
            other => Err(format!(
                "Expected top-level keyword (system/global/channel/extern/always/eventually/val), found {:?}",
                other
            )),
        }
    }

    // ========================================================================
    // GLOBAL DECLARATION: global val name: Type = expr
    // ========================================================================

    fn parse_global(&mut self) -> Result<TopLevel, String> {
        self.expect(&Token::Global)?;
        let decl = self.parse_declaration()?;
        Ok(TopLevel::GlobalDecl(GlobalDeclaration { declaration: decl }))
    }

    // ========================================================================
    // CHANNEL DECLARATION: channel Name : Type
    // ========================================================================

    fn parse_channel_decl(&mut self) -> Result<ChannelDeclaration, String> {
        // consume "channel" (which is an Ident token)
        self.advance();

        let name = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected channel name, found {:?}", other)),
        };

        self.expect(&Token::Colon)?;
        let type_ = self.parse_type()?;

        Ok(ChannelDeclaration { name, type_ })
    }

    // ========================================================================
    // EXTERN DECLARATION: extern ReturnType name(param: Type, ...)
    // ========================================================================

    fn parse_extern(&mut self) -> Result<ExternDeclaration, String> {
        self.expect(&Token::Extern)?;
        let return_type = self.parse_type()?;

        let name = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected extern function name, found {:?}", other)),
        };

        self.expect(&Token::LParen)?;
        let mut params = Vec::new();

        if !matches!(self.peek(), Some(Token::RParen)) {
            loop {
                let pname = match self.advance() {
                    Some(Token::Ident(n)) => n,
                    other => return Err(format!("Expected param name, found {:?}", other)),
                };
                self.expect(&Token::Colon)?;
                let ptype = self.parse_type()?;
                params.push(Declaration { name: pname, type_: ptype, initial_value: None });

                match self.peek() {
                    Some(Token::Comma) => { self.advance(); }
                    Some(Token::RParen) => break,
                    other => return Err(format!("Expected ',' or ')', found {:?}", other)),
                }
            }
        }

        self.expect(&Token::RParen)?;
        Ok(ExternDeclaration { name, params, return_type, ownership: None })
    }

    // ========================================================================
    // TEMPORAL CONSTRAINTS: always(expr) / eventually(expr)
    // ========================================================================

    fn parse_temporal_constraint(&mut self) -> Result<Constraint, String> {
        match self.advance() {
            Some(Token::Always) => {
                self.expect(&Token::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(Constraint::Always { expr })
            }
            Some(Token::Eventually) => {
                self.expect(&Token::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                Ok(Constraint::Eventually { expr, bound: 20 })
            }
            Some(Token::Limit) => {
                self.expect(&Token::LParen)?;
                let expr = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                // Limit is treated as Always for now (safety constraint)
                Ok(Constraint::Always { expr })
            }
            other => Err(format!("Expected always/eventually/limit, found {:?}", other)),
        }
    }

    // ========================================================================
    // SYSTEM: system Name { body... }
    // ========================================================================

    fn parse_system(&mut self) -> Result<System, String> {
        self.expect(&Token::System)?;

        let name = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected system name, found {:?}", other)),
        };

        self.expect(&Token::LBrace)?;

        let mut declarations = Vec::new();
        let mut rules = Vec::new();

        while self.peek().map_or(false, |t| *t != Token::RBrace) {
            match self.peek() {
                Some(Token::Val) => {
                    declarations.push(self.parse_declaration()?);
                }
                Some(Token::Rule) => {
                    rules.push(self.parse_rule()?);
                }
                // always/eventually inside system body — store as a synthetic rule
                Some(Token::Always) | Some(Token::Eventually) => {
                    let c = self.parse_temporal_constraint()?;
                    rules.push(Rule {
                        name: "__constraint__".to_string(),
                        body: vec![Stmt::Constraint(c)],
                    });
                }
                other => return Err(format!(
                    "Expected 'val', 'rule', 'always', or 'eventually' in system body, found {:?}",
                    other
                )),
            }
        }

        self.expect(&Token::RBrace)?;
        Ok(System { name, declarations, rules })
    }

    // ========================================================================
    // RULE: rule name { body... }
    // ========================================================================

    fn parse_rule(&mut self) -> Result<Rule, String> {
        self.expect(&Token::Rule)?;

        let name = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected rule name, found {:?}", other)),
        };

        self.expect(&Token::LBrace)?;

        let mut body = Vec::new();
        while self.peek().map_or(false, |t| *t != Token::RBrace) {
            body.push(self.parse_statement()?);
        }

        self.expect(&Token::RBrace)?;
        Ok(Rule { name, body })
    }

    // ========================================================================
    // STATEMENTS inside rules
    // ========================================================================

    fn parse_statement(&mut self) -> Result<Stmt, String> {
        match self.peek() {
            Some(Token::Val)        => self.parse_declaration().map(Stmt::Declaration),
            Some(Token::Next)       => self.parse_next_assignment().map(Stmt::Assertion),
            Some(Token::Always)
            | Some(Token::Eventually)
            | Some(Token::Limit) => {
                self.parse_temporal_constraint().map(Stmt::Constraint)
            }
            // send(channel, expr) — "send" lexed as Ident
            Some(Token::Ident(s)) if s == "send" => {
                self.parse_send_stmt().map(Stmt::Assertion)
            }
            // recv(channel, var) — "recv" lexed as Ident
            Some(Token::Ident(s)) if s == "recv" => {
                self.parse_recv_stmt().map(Stmt::Assertion)
            }
            // Bare identifier expression (e.g. assert-style: var == expr)
            Some(Token::Ident(_)) => {
                let expr = self.parse_expr()?;
                Ok(Stmt::Assertion(Assertion { expr }))
            }
            other => Err(format!("Expected statement, found {:?}", other)),
        }
    }

    // next(x) = expr
    fn parse_next_assignment(&mut self) -> Result<Assertion, String> {
        self.expect(&Token::Next)?;
        self.expect(&Token::LParen)?;

        let name = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected variable name in next(), found {:?}", other)),
        };

        self.expect(&Token::RParen)?;
        self.expect(&Token::Assign)?;
        let expr = self.parse_expr()?;

        Ok(Assertion {
            expr: Expr::Binary {
                left:  Box::new(Expr::Variable { name, is_next: true }),
                op:    BinaryOp::Assign,
                right: Box::new(expr),
            },
        })
    }

    // send(channel, expr)
    fn parse_send_stmt(&mut self) -> Result<Assertion, String> {
        self.advance(); // consume "send" Ident
        self.expect(&Token::LParen)?;

        let channel = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected channel name in send(), found {:?}", other)),
        };

        self.expect(&Token::Comma)?;
        let value = self.parse_expr()?;
        self.expect(&Token::RParen)?;

        Ok(Assertion {
            expr: Expr::Send { channel, value: Box::new(value) },
        })
    }

    // recv(channel, var)
    fn parse_recv_stmt(&mut self) -> Result<Assertion, String> {
        self.advance(); // consume "recv" Ident
        self.expect(&Token::LParen)?;

        let channel = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected channel name in recv(), found {:?}", other)),
        };

        self.expect(&Token::Comma)?;

        // Target variable name (just consume it — assignment target)
        let _target = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected variable name in recv(), found {:?}", other)),
        };

        self.expect(&Token::RParen)?;

        Ok(Assertion {
            expr: Expr::Recv { channel },
        })
    }

    // ========================================================================
    // DECLARATION: val name: Type [= expr]
    // ========================================================================

    fn parse_declaration(&mut self) -> Result<Declaration, String> {
        self.expect(&Token::Val)?;

        let name = match self.advance() {
            Some(Token::Ident(n)) => n,
            other => return Err(format!("Expected variable name, found {:?}", other)),
        };

        // Type annotation is optional: can be "val x: Int = 0" or "val x = 0"
        let type_ = if matches!(self.peek(), Some(Token::Colon)) {
            self.advance(); // consume :
            Some(self.parse_type()?)
        } else {
            None
        };

        // Initial value is optional
        let initial_value = if matches!(self.peek(), Some(Token::Assign)) {
            self.advance(); // consume =
            Some(self.parse_expr()?)
        } else {
            None
        };

        // If type is None, infer from initial value
        let type_ = match type_ {
            Some(t) => t,
            None => {
                // Infer type from initial value
                if let Some(ref expr) = initial_value {
                    match expr {
                        Expr::Literal(Literal::Int(_)) => Type::Int,
                        Expr::Literal(Literal::Float(_)) => Type::Float,
                        Expr::Literal(Literal::Bool(_)) => Type::Bool,
                        _ => Type::Float, // Default to Float
                    }
                } else {
                    return Err(format!("Variable '{}' requires either a type annotation or an initial value for type inference", name));
                }
            }
        };

        Ok(Declaration { name, type_, initial_value })
    }

    // ========================================================================
    // TYPE ANNOTATION
    // ========================================================================

    fn parse_type(&mut self) -> Result<Type, String> {
        match self.peek().cloned() {
            Some(Token::Star) => {
                self.advance();
                let inner = match self.advance() {
                    Some(Token::TypeFloat) => Type::Float,
                    Some(Token::TypeInt)   => Type::Int,
                    Some(Token::TypeByte)  => Type::Byte,
                    Some(Token::TypeBool)  => Type::Bool,
                    other => return Err(format!("Expected type after *, found {:?}", other)),
                };
                if matches!(self.peek(), Some(Token::LBracket)) {
                    self.advance();
                    let size = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    Ok(Type::Array(Box::new(inner), Box::new(size)))
                } else {
                    Ok(Type::Pointer(Box::new(inner)))
                }
            }
            Some(Token::TypeInt)   => { self.advance(); Ok(Type::Int) }
            Some(Token::TypeFloat) => { self.advance(); Ok(Type::Float) }
            Some(Token::TypeByte)  => { self.advance(); Ok(Type::Byte) }
            Some(Token::TypeBool)  => { self.advance(); Ok(Type::Bool) }
            Some(Token::Void)      => { self.advance(); Ok(Type::Void) }
            other => Err(format!("Expected type, found {:?}", other)),
        }
    }

    // ========================================================================
    // EXPRESSION PARSING (comparison > term > factor precedence)
    // ========================================================================

    fn parse_expr(&mut self) -> Result<Expr, String> {
        self.parse_comparison()
    }

    fn parse_comparison(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_term()?;

        loop {
            let op = match self.peek() {
                Some(Token::Eq) => BinaryOp::Eq,
                Some(Token::Ne) => BinaryOp::Ne,
                Some(Token::Lt) => BinaryOp::Lt,
                Some(Token::Le) => BinaryOp::Le,
                Some(Token::Gt) => BinaryOp::Gt,
                Some(Token::Ge) => BinaryOp::Ge,
                // = used as equality in assert/limit context
                Some(Token::Assign) => {
                    // Only treat as equality if NOT followed by a next(x) target
                    // (next assignments handled in parse_next_assignment)
                    BinaryOp::Eq
                }
                _ => break,
            };
            self.advance();
            let right = self.parse_term()?;
            left = Expr::Binary { left: Box::new(left), op, right: Box::new(right) };
        }

        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_factor()?;

        loop {
            let op = match self.peek() {
                Some(Token::Plus)  => BinaryOp::Add,
                Some(Token::Minus) => BinaryOp::Sub,
                _ => break,
            };
            self.advance();
            let right = self.parse_factor()?;
            left = Expr::Binary { left: Box::new(left), op, right: Box::new(right) };
        }

        Ok(left)
    }

    fn parse_factor(&mut self) -> Result<Expr, String> {
        let mut left = self.parse_primary()?;

        loop {
            let op = match self.peek() {
                Some(Token::Star)   => BinaryOp::Mul,
                Some(Token::Slash)  => BinaryOp::Div,
                Some(Token::Percent) => BinaryOp::Mod,
                _ => break,
            };
            self.advance();
            let right = self.parse_primary()?;
            left = Expr::Binary { left: Box::new(left), op, right: Box::new(right) };
        }

        Ok(left)
    }

    fn parse_primary(&mut self) -> Result<Expr, String> {
        let mut expr = match self.peek().cloned() {
            Some(Token::LParen) => {
                self.advance();
                let inner = self.parse_expr()?;
                self.expect(&Token::RParen)?;
                inner
            }

            Some(Token::IntLiteral(v)) => {
                self.advance();
                Expr::Literal(Literal::Int(v))
            }
            Some(Token::FloatLiteral(s)) => {
                let v = s.parse().unwrap_or(0.0);
                self.advance();
                Expr::Literal(Literal::Float(v))
            }
            Some(Token::True) => {
                self.advance();
                Expr::Literal(Literal::Bool(true))
            }
            Some(Token::False) => {
                self.advance();
                Expr::Literal(Literal::Bool(false))
            }

            Some(Token::New) => {
                self.advance(); // consume 'new'
                self.expect(&Token::LParen)?;
                let iv = self.parse_expr()?;
                self.expect(&Token::RParen)?;

                let array_size = if matches!(self.peek(), Some(Token::LBracket)) {
                    self.advance();
                    let sz = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    Some(Box::new(sz))
                } else {
                    None
                };

                Expr::Alloc { initial_value: Box::new(iv), array_size }
            }

            Some(Token::Ident(name)) => {
                self.advance();

                if matches!(self.peek(), Some(Token::LParen)) {
                    // Function call
                    self.advance();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Some(Token::RParen)) {
                        loop {
                            args.push(self.parse_expr()?);
                            match self.peek() {
                                Some(Token::Comma) => { self.advance(); }
                                Some(Token::RParen) => break,
                                other => return Err(format!("Expected ',' or ')', found {:?}", other)),
                            }
                        }
                    }
                    self.expect(&Token::RParen)?;
                    Expr::ExternCall { name, args }
                } else if matches!(self.peek(), Some(Token::LBracket)) {
                    self.advance();
                    let idx = self.parse_expr()?;
                    self.expect(&Token::RBracket)?;
                    Expr::ArrayAccess {
                        array: Box::new(Expr::Variable { name, is_next: false }),
                        index: Box::new(idx),
                    }
                } else {
                    Expr::Variable { name, is_next: false }
                }
            }

            other => return Err(format!("Expected expression, found {:?}", other)),
        };

        // Postfix array access
        while matches!(self.peek(), Some(Token::LBracket)) {
            self.advance();
            let idx = self.parse_expr()?;
            self.expect(&Token::RBracket)?;
            expr = Expr::ArrayAccess {
                array: Box::new(expr),
                index: Box::new(idx),
            };
        }

        Ok(expr)
    }
}

// ============================================================================
// PUBLIC API
// ============================================================================

pub fn parse(tokens: Vec<(Token, std::ops::Range<usize>)>) -> Result<Program, String> {
    let stream: Vec<Token> = tokens.into_iter().map(|(t, _)| t).collect();
    Parser::new(stream).parse_program()
}

pub fn parse_source(source: &str) -> Result<Program, String> {
    let tokens = crate::lexer::tokenize(source)
        .map_err(|e| format!("Lexical errors: {:?}", e))?;
    parse(tokens)
}

// ============================================================================
// TESTS
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::tokenize;

    #[test]
    fn test_parse_system_with_rule() {
        let source = r#"
            system Counter {
                val count: Int = 0
                rule step { next(count) = count + 1 }
            }
        "#;
        assert!(parse(tokenize(source).unwrap()).is_ok());
    }

    #[test]
    fn test_parse_always_in_system() {
        let source = r#"
            system Safe {
                val count: Int = 0
                rule step { next(count) = count + 1 }
                always(count >= 0)
            }
        "#;
        assert!(parse(tokenize(source).unwrap()).is_ok());
    }

    #[test]
    fn test_parse_channel_and_send_recv() {
        let source = r#"
            channel Pipe : Float

            system Ping {
                val x: Float = 0.0
                rule step {
                    next(x) = x + 1.0
                    send(Pipe, x)
                }
            }

            system Pong {
                val y: Float = 0.0
                rule step {
                    recv(Pipe, y)
                }
            }
        "#;
        assert!(parse(tokenize(source).unwrap()).is_ok());
    }

    #[test]
    fn test_parse_global_decl() {
        let source = "global val counter: Int = 0";
        assert!(parse(tokenize(source).unwrap()).is_ok());
    }

    #[test]
    fn test_parse_optional_init() {
        let source = r#"
            system Test {
                val x: Int = 0
                val y: Float
            }
        "#;
        // val y: Float has no initial value — should still parse
        assert!(parse(tokenize(source).unwrap()).is_ok());
    }
}

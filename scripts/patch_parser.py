import sys

path = r"C:\Users\bainb\Desktop\Coding\My Programming Languages\Axiom\src\rax\src\parser.rs"
with open(path, encoding='utf-8') as f:
    src = f.read()

# Fix 1: add Val + assert/limit to parse_top_level
old1 = '            other => Err(format!(\n                "Expected top-level keyword (system/global/channel/extern/always/eventually), found {:?}",\n                other\n            )),'
new1 = '''            // Bare 'val' at top-level (safety_guard.ax style)
            Some(Token::Val) => {
                let decl = self.parse_declaration()?;
                Ok(TopLevel::GlobalDecl(GlobalDeclaration { declaration: decl }))
            }
            // assert / limit at top-level: consume and stub
            Some(Token::Ident(s)) if s == "assert" || s == "limit" => {
                self.advance();
                let _expr = self.parse_expr()?;
                Ok(TopLevel::GlobalDecl(GlobalDeclaration {
                    declaration: Declaration {
                        name: "__stub__".to_string(),
                        type_: Type::Int,
                        initial_value: None,
                    }
                }))
            }
            other => Err(format!("Expected top-level keyword, found {:?}", other)),'''

if old1 in src:
    src = src.replace(old1, new1)
    print("Fix 1 applied OK")
else:
    print("Fix 1 NOT FOUND, trying alternate search...")
    idx = src.find('Expected top-level keyword (system')
    print(f"  Found at idx={idx}, context: {repr(src[idx-50:idx+100])}")
    sys.exit(1)

# Fix 2: make ': Type' optional in parse_declaration
old2 = "        self.expect(&Token::Colon)?;\n        let type_ = self.parse_type()?;\n\n        // Initial value is optional\n        let initial_value = if matches!(self.peek(), Some(Token::Assign)) {\n            self.advance(); // consume =\n            Some(self.parse_expr()?)\n        } else {\n            None\n        };\n\n        Ok(Declaration { name, type_, initial_value })"
new2 = """        // ': Type' is optional -- infer from initial value if absent
        let explicit_type = if matches!(self.peek(), Some(Token::Colon)) {
            self.advance();
            Some(self.parse_type()?)
        } else {
            None
        };

        // Initial value is optional
        let initial_value = if matches!(self.peek(), Some(Token::Assign)) {
            self.advance();
            Some(self.parse_expr()?)
        } else {
            None
        };

        // Resolve type
        let type_ = explicit_type.unwrap_or_else(|| {
            match &initial_value {
                Some(Expr::Literal(Literal::Int(_)))   => Type::Int,
                Some(Expr::Literal(Literal::Float(_))) => Type::Float,
                Some(Expr::Literal(Literal::Bool(_)))  => Type::Bool,
                _ => Type::Float,
            }
        });

        Ok(Declaration { name, type_, initial_value })"""

if old2 in src:
    src = src.replace(old2, new2)
    print("Fix 2 applied OK")
else:
    print("Fix 2 NOT FOUND")
    idx = src.find("Initial value is optional")
    print(f"  Context: {repr(src[idx-200:idx+50])}")
    sys.exit(1)

with open(path, 'w', encoding='utf-8') as f:
    f.write(src)
print("parser.rs patched successfully.")

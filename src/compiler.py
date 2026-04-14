from lark import Lark, Transformer, v_args, UnexpectedInput, UnexpectedCharacters, UnexpectedToken
from dataclasses import dataclass
from typing import List, Union, Optional

# --- AST / ALT Node Definitions ---

@dataclass
class Expr:
    pass

@dataclass
class Literal(Expr):
    value: Union[int, float]

@dataclass
class Variable(Expr):
    name: str
    is_next: bool = False  # For next(x)

@dataclass
class Alloc(Expr):
    value: Expr

@dataclass
class ArrayTypeDecl(Expr):
    """Represents a sized array type: *Float[1024] or *Byte[size]"""
    base_type: str  # "*Float", "*Byte", etc.
    size_expr: Expr  # Expression for array size

@dataclass
class ArrayAccess(Expr):
    """Represents array[index] access"""
    array_name: str
    index: Expr

@dataclass
class ExternCallExpr(Expr):
    """External function call as an expression (for use in assignments)."""
    func_name: str
    args: List[Expr]

@dataclass
class Binary(Expr):
    left: Expr
    op: str
    right: Expr

@dataclass
class Statement:
    pass

@dataclass
class Declaration(Statement):
    name: str
    type: str
    initial_value: Optional[Expr] = None
    array_size: Optional[Expr] = None  # Beta-4: For sized arrays like *Float[1024]

@dataclass
class Assertion(Statement):
    expr: Expr

@dataclass
class Constraint(Statement):
    expr: Expr
    temporal_op: Optional[str] = None  # 'always', 'eventually', None (= 'limit')

@dataclass
class ChannelDecl(Statement):
    name: str
    type: str

@dataclass
class GlobalDecl(Statement):
    """Beta-5: Global shared variable accessible by all systems"""
    declaration: Declaration  # The underlying declaration (name, type, initial_value, array_size)

@dataclass
class Send(Statement):
    channel: str
    value: Expr

@dataclass
class Recv(Statement):
    channel: str
    var_name: str

@dataclass
class Free(Statement):
    var_name: str

@dataclass
class OwnershipAnnotation:
    """Tracks pointer ownership for FFI parameters."""
    param_name: str
    ownership_type: str  # 'borrows' or 'consumes'

@dataclass
class ExternDecl(Statement):
    """External function declaration (FFI bridge) with contracts."""
    name: str
    return_type: Optional[str]  # None for void
    param_types: List[str]  # List of parameter types
    param_names: List[str]  # Parameter names for requires clauses
    return_var: Optional[str]  # Named return variable (e.g., "as temp")
    requires: List[Expr]  # Pre-conditions on parameters
    ensures: List[Expr]   # Post-conditions on return value
    ownership: List[OwnershipAnnotation]  # Pointer ownership annotations

@dataclass
class ExternCall(Statement):
    """Call to an external function (Action Model or Observation Model)."""
    func_name: str
    args: List[Expr]
    target_var: Optional[str] = None  # For Observation Model: val x = extern_func()

@dataclass
class Rule(Statement):
    name: str
    body: List[Statement]

@dataclass
class System(Statement):
    name: str
    body: List[Statement]

# --- Grammar ---
# Global-scope val/assert/limit are supported by wrapping them in an
# implicit "__global__" system during transformation.

AXIOM_GRAMMAR = r"""
    start: (system | channel_decl | extern_decl | global_decl | stmt)*

    channel_decl: "channel" IDENT ":" TYPE
    global_decl: "global" decl  -> global_declaration
    system: "system" IDENT "{" (stmt | system)* "}"
    extern_decl: "extern" ret_type IDENT "(" param_list? ")" extern_tail
    extern_tail: "as" IDENT ownership_list? contract*  -> extern_with_return
               | ownership_list? contract*             -> extern_without_return
    ownership_list: ownership_annotation ("," ownership_annotation)*
    ownership_annotation: "borrows" "(" IDENT ")" -> borrows_clause
                      | "consumes" "(" IDENT ")" -> consumes_clause
    ret_type: TYPE -> ret_type_float
             | "void" -> ret_type_void
    param_list: param ("," param)*
    param: IDENT ":" TYPE
    contract: "requires" "(" expr ")" -> requires_clause
            | "ensures" "(" expr ")"  -> ensures_clause

    ?stmt: decl
         | rule_stmt
         | assert_stmt
         | limit_stmt
         | always_stmt
         | eventually_stmt
         | send_stmt
         | recv_stmt
         | free_stmt
         | expr          -> logic_stmt

    decl: "val" IDENT ":" array_type "=" expr -> decl_full
        | "val" IDENT ":" array_type          -> decl_type
        | "val" IDENT "=" expr          -> decl_init

    array_type: TYPE "[" expr "]" -> array_type_sized
              | TYPE               -> array_type_plain

    rule_stmt:      "rule" IDENT "{" (stmt)* "}"
    assert_stmt:    "assert" expr
    limit_stmt:     "limit" expr
    always_stmt:    "always" "(" expr ")"
    eventually_stmt:"eventually" "(" expr ")"
    send_stmt:      "send" "(" IDENT "," expr ")"
    recv_stmt:      "recv" "(" IDENT "," IDENT ")"
    free_stmt:      "free" "(" IDENT ")"
    arg_list: expr ("," expr)*

    ?expr: comparison

    ?comparison: term (COMPARISON_OP term)*
    ?term: factor (ARITH_OP factor)*
    ?factor: "next" "(" IDENT ")" -> next_var
           | "new"  "(" expr ")"  -> alloc_expr
           | IDENT "(" arg_list ")" -> extern_call_expr
           | IDENT "(" ")"          -> extern_call_expr_null
           | IDENT "[" expr "]"    -> array_access
           | IDENT                -> var
           | NUMBER               -> lit
           | "(" expr ")"

    TYPE: "*Float" | "Float" | "Int" | "Bool" | "Byte" | "*Byte"
    IDENT: /[a-zA-Z_][a-zA-Z0-9_]*/
    NUMBER: /-?[0-9]*\.?[0-9]+/
    COMPARISON_OP: "=" | "==" | "<" | ">" | "<=" | ">="
    ARITH_OP: "+" | "-" | "*" | "/"

    %import common.WS
    %ignore WS
    %import common.CPP_COMMENT
    %ignore CPP_COMMENT
"""

# --- Transformer (Parse Tree -> ALT) ---

@v_args(inline=True)
class AxiomTransformer(Transformer):
    def start(self, *items):
        # Collect top-level statements (non-system, non-channel, non-global) and
        # wrap them in an implicit "__global__" System so the solver
        # always operates on System nodes uniformly.
        # Beta-5: GlobalDecl stays at top level (shared across all systems)
        global_stmts = []
        result = []
        for item in items:
            if isinstance(item, (System, ChannelDecl, GlobalDecl)):
                result.append(item)
            else:
                global_stmts.append(item)
        if global_stmts:
            result.insert(0, System("__global__", global_stmts))
        return result

    def system(self, name, *body):
        return System(str(name), list(body))

    def decl_full(self, name, type_node, initial_value):
        # Beta-4: Handle array types
        if isinstance(type_node, ArrayTypeDecl):
            return Declaration(str(name), type_node.base_type, initial_value, type_node.size_expr)
        return Declaration(str(name), str(type_node), initial_value)

    def decl_type(self, name, type_node):
        # Beta-4: Handle array types
        if isinstance(type_node, ArrayTypeDecl):
            return Declaration(str(name), type_node.base_type, None, type_node.size_expr)
        return Declaration(str(name), str(type_node), None)

    def decl_init(self, name, initial_value):
        # Infer type from literal: int-looking → Int, else Float
        if isinstance(initial_value, Literal) and initial_value.value == int(initial_value.value):
            inferred = "Int"
        else:
            inferred = "Float"
        return Declaration(str(name), inferred, initial_value)

    def channel_decl(self, name, type_node):
        return ChannelDecl(str(name), str(type_node))
    
    def global_declaration(self, decl_node):
        """Beta-5: Global shared variable declaration"""
        return GlobalDecl(decl_node)

    def send_stmt(self, channel, expr):
        return Send(str(channel), expr)

    def recv_stmt(self, channel, var_name):
        return Recv(str(channel), str(var_name))

    def free_stmt(self, var_name):
        return Free(str(var_name))

    def ret_type_float(self, type_token):
        """Float return type"""
        return str(type_token)
    
    def ret_type_void(self):
        """void return type"""
        return "void"

    def extern_decl(self, *args):
        """extern Float get_temperature() as temp ensures(temp >= -273.15)"""
        # Lark passes: ret_type, name, [param_list], extern_tail
        # But param_list might be omitted if empty
        ret_type_node = args[0]
        name = args[1]
        
        # Check if we have param_list or not
        if len(args) == 3:
            param_list = None
            extern_tail = args[2]
        else:
            param_list = args[2]
            extern_tail = args[3]
        
        # Extract return type from the ret_type node (now properly transformed)
        ret_type = str(ret_type_node) if ret_type_node else None
        ret = None if ret_type == "void" else ret_type
        func_name = str(name)
        
        # Parse parameters
        param_types = []
        param_names = []
        if param_list:
            # param_list might be a Tree or already flattened
            children = param_list.children if hasattr(param_list, 'children') else [param_list]
            for p in children:
                # p might be a Tree (param rule) or already processed
                if hasattr(p, 'children'):
                    param_names.append(str(p.children[0]))
                    param_types.append(str(p.children[1]))
        
        # Parse extern_tail (either extern_with_return or extern_without_return)
        return_var_name = None
        ownership_list = []
        requires = []
        ensures = []
        
        if str(extern_tail.data) == 'extern_with_return':
            # Structure: "as" IDENT ownership_list? contract*
            # extern_with_return children: [Token('IDENT'), ownership_list?, contract...]
            return_var_name = str(extern_tail.children[0])  # The IDENT
            
            # Check if there's an ownership_list (child[1] might be ownership_list or first contract)
            idx = 1
            if idx < len(extern_tail.children):
                child = extern_tail.children[idx]
                if hasattr(child, 'data') and str(child.data) == 'ownership_list':
                    # Extract ownership annotations
                    for ownership_node in child.children:
                        if str(ownership_node.data) == 'borrows_clause':
                            borrowed_param = str(ownership_node.children[0])
                            ownership_list.append(OwnershipAnnotation(borrowed_param, 'borrows'))
                        elif str(ownership_node.data) == 'consumes_clause':
                            consumed_param = str(ownership_node.children[0])
                            ownership_list.append(OwnershipAnnotation(consumed_param, 'consumes'))
                    idx += 1
            
            # Rest are contracts
            contracts = extern_tail.children[idx:]
        else:
            # extern_without_return: ownership_list? contract*
            idx = 0
            if idx < len(extern_tail.children):
                child = extern_tail.children[idx]
                if hasattr(child, 'data') and str(child.data) == 'ownership_list':
                    # Extract ownership annotations
                    for ownership_node in child.children:
                        if str(ownership_node.data) == 'borrows_clause':
                            borrowed_param = str(ownership_node.children[0])
                            ownership_list.append(OwnershipAnnotation(borrowed_param, 'borrows'))
                        elif str(ownership_node.data) == 'consumes_clause':
                            consumed_param = str(ownership_node.children[0])
                            ownership_list.append(OwnershipAnnotation(consumed_param, 'consumes'))
                    idx += 1
            
            # Rest are contracts
            contracts = extern_tail.children[idx:]
        
        # Parse contracts (they're still Trees since we don't have transformers)
        for contract in contracts:
            # contract is a Tree with .data and .children
            if str(contract.data) == 'requires_clause':
                requires.append(contract.children[0])
            elif str(contract.data) == 'ensures_clause':
                ensures.append(contract.children[0])
        
        return ExternDecl(func_name, ret, param_types, param_names, 
                         return_var_name, requires, ensures, ownership_list)

    def rule_stmt(self, name, *body):
        return Rule(str(name), list(body))

    def assert_stmt(self, expr):
        return Assertion(expr)

    def limit_stmt(self, expr):
        return Constraint(expr, temporal_op=None)

    def always_stmt(self, expr):
        return Constraint(expr, temporal_op="always")

    def eventually_stmt(self, expr):
        return Constraint(expr, temporal_op="eventually")

    def logic_stmt(self, expr):
        return Assertion(expr)

    def lit(self, n):
        if "." in n:
            return Literal(float(n))
        return Literal(int(n))

    def var(self, s):
        return Variable(str(s))

    def next_var(self, s):
        return Variable(str(s), is_next=True)

    def alloc_expr(self, expr):
        return Alloc(expr)

    def extern_call_expr(self, func_name, args):
        """Extern call as expression: get_sensor_data(trigger)"""
        arg_list = list(args.children) if args else []
        return ExternCallExpr(str(func_name), arg_list)

    def extern_call_expr_null(self, func_name):
        """Extern call with no args: get_value()"""
        return ExternCallExpr(str(func_name), [])

    # Beta-4: Array type and access
    def array_type_sized(self, type_node, size_expr):
        """Sized array type: *Float[1024]"""
        return ArrayTypeDecl(str(type_node), size_expr)
    
    def array_type_plain(self, type_node):
        """Plain type (no size): *Float"""
        return str(type_node)
    
    def array_access(self, name, index):
        """Array indexing: buffer[i]"""
        return ArrayAccess(str(name), index)

    def comparison(self, left, op, right):
        return Binary(left, str(op), right)

    def term(self, left, op, right):
        return Binary(left, str(op), right)

# --- Compiler Frontend Class ---

class AxiomParseError(Exception):
    """Raised when the .ax source contains a syntax error."""
    pass

class AxiomCompiler:
    def __init__(self):
        self.parser = Lark(AXIOM_GRAMMAR, parser='lalr', transformer=AxiomTransformer())

    def parse(self, text: str) -> List[Statement]:
        try:
            return self.parser.parse(text)
        except UnexpectedCharacters as e:
            raise AxiomParseError(
                f"Unexpected character at line {e.line}, column {e.column}: "
                f"'{e.char}'\n  Context: {e.get_context(text)}"
            ) from e
        except UnexpectedToken as e:
            raise AxiomParseError(
                f"Unexpected token '{e.token}' (expected one of {e.expected}) "
                f"at line {e.line}, column {e.column}\n  Context: {e.get_context(text)}"
            ) from e
        except UnexpectedInput as e:
            raise AxiomParseError(f"Parse error: {e}") from e


if __name__ == "__main__":
    compiler = AxiomCompiler()

    # Test 1: global scope (safety_guard style)
    global_test = """
val core_temp: Int
assert core_temp = 95
limit core_temp < 100
"""
    print("=== Global Scope Test ===")
    alt = compiler.parse(global_test)
    for node in alt:
        print(node)

    # Test 2: system scope
    system_test = """
system HeatMonitor {
    val core_temp = 70.0
    rule step {
        next(core_temp) = core_temp + 1.0
    }
    always(core_temp < 100.0)
}
"""
    print("\n=== System Scope Test ===")
    alt = compiler.parse(system_test)
    for node in alt:
        print(node)

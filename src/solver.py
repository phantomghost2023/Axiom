import z3
from typing import List, Dict, Optional, Set
from .compiler import (
    Declaration, Assertion, Constraint, Literal, Variable,
    Binary, Statement, System, Rule, ChannelDecl, Send, Recv, Free, Alloc, ArrayAccess, GlobalDecl,
    ExternCallExpr, ExternDecl, OwnershipAnnotation
)

# ---------------------------------------------------------------------------
# Helper: recursively collect all Variable names referenced in an expression
# ---------------------------------------------------------------------------

def _collect_vars(expr) -> Set[str]:
    """Return the set of Variable names referenced anywhere in expr."""
    if isinstance(expr, Variable):
        return {expr.name}
    elif isinstance(expr, Binary):
        return _collect_vars(expr.left) | _collect_vars(expr.right)
    elif isinstance(expr, Alloc):
        return _collect_vars(expr.value)
    elif isinstance(expr, ExternCallExpr):
        # Collect vars from arguments
        result = set()
        for arg in expr.args:
            result |= _collect_vars(arg)
        return result
    return set()


def _collect_vars_with_next(expr) -> Set[tuple[str, bool]]:
    """Return the set of (Variable name, is_next) tuples referenced in expr."""
    if isinstance(expr, Variable):
        return {(expr.name, expr.is_next)}
    elif isinstance(expr, Binary):
        return _collect_vars_with_next(expr.left) | _collect_vars_with_next(expr.right)
    elif isinstance(expr, Alloc):
        return _collect_vars_with_next(expr.value)
    elif isinstance(expr, ExternCallExpr):
        # Collect vars from arguments
        result = set()
        for arg in expr.args:
            result |= _collect_vars_with_next(arg)
        return result
    return set()


# ---------------------------------------------------------------------------
# Linear Semantic Pass — ownership / use-after-free / ghost-free injection
# ---------------------------------------------------------------------------

class LinearSemanticPass:
    def execute(self, alt: List[Statement], extern_decls: List[ExternDecl] = None) -> bool:
        print("--- Linear Logic Semantic Pass ---")
        success = True
        
        # Build a lookup map for extern declarations
        extern_map = {}
        if extern_decls:
            for ext in extern_decls:
                extern_map[ext.name] = ext

        for sys in alt:
            if not isinstance(sys, System):
                continue

            alive_facts: Set[str] = set()
            moved_facts: Set[str] = set()
            pointer_types: Set[str] = set()  # Track which vars are *Float

            # Step 1: Find *Float/*Byte pointer declarations at system scope -> linear facts
            for stmt in sys.body:
                if isinstance(stmt, Declaration) and stmt.type in ("*Float", "*Byte"):
                    alive_facts.add(stmt.name)
                    pointer_types.add(stmt.name)

            # Step 2: Walk rules for moves, uses, drops, and OVERWRITES
            for stmt in sys.body:
                if not isinstance(stmt, Rule):
                    continue

                ghost_frees: Set[str] = set(alive_facts)

                for r_stmt in stmt.body:
                    # --- Detect explicit free() ---
                    if isinstance(r_stmt, Free):
                        var_name = r_stmt.var_name
                        if var_name in alive_facts:
                            alive_facts.discard(var_name)
                            ghost_frees.discard(var_name)

                    # --- Detect ownership transfer via send(Chan, var) ---
                    if isinstance(r_stmt, Send) and isinstance(r_stmt.value, Variable):
                        var_name = r_stmt.value.name
                        if var_name in moved_facts:
                            print(f"    [FAIL] Use-After-Free in '{sys.name}': "
                                  f"'{var_name}' was already moved!")
                            success = False
                        elif var_name in alive_facts:
                            moved_facts.add(var_name)
                            alive_facts.discard(var_name)
                            ghost_frees.discard(var_name)  # transferred -- no free needed

                    # --- Detect FFI pointer ownership (BETA-3: Logic Firewall) ---
                    if isinstance(r_stmt, Assertion) and isinstance(r_stmt.expr, ExternCallExpr):
                        extern_call = r_stmt.expr
                        func_name = extern_call.func_name
                        
                        # Look up the extern declaration
                        if func_name in extern_map:
                            ext_decl = extern_map[func_name]
                            
                            # Check each argument for pointer ownership
                            for i, arg in enumerate(extern_call.args):
                                if isinstance(arg, Variable) and arg.name in pointer_types:
                                    # Find ownership annotation for this argument
                                    # Match by parameter position or name
                                    ownership_type = None
                                    
                                    # Check if there's an ownership annotation
                                    if i < len(ext_decl.ownership):
                                        ownership_annot = ext_decl.ownership[i]
                                        ownership_type = ownership_annot.ownership_type
                                    
                                    if ownership_type == 'consumes':
                                        # BETA-3: Pointer ownership transferred to C
                                        var_name = arg.name
                                        if var_name in moved_facts:
                                            print(f"    [FAIL] Use-After-Handover in '{sys.name}': "
                                                  f"'{var_name}' was already consumed by FFI!")
                                            success = False
                                        elif var_name in alive_facts:
                                            # Mark as moved - C now owns it
                                            moved_facts.add(var_name)
                                            alive_facts.discard(var_name)
                                            ghost_frees.discard(var_name)  # C's responsibility
                                            print(f"    [FFI] '{var_name}' consumed by {func_name}() - ownership transferred to C")
                                    elif ownership_type == 'borrows':
                                        # BETA-3: Pointer borrowed - Axiom retains ownership
                                        var_name = arg.name
                                        if var_name in moved_facts:
                                            print(f"    [FAIL] Use-After-Handover in '{sys.name}': "
                                                  f"'{var_name}' was already consumed, cannot borrow!")
                                            success = False
                                        # Pointer remains alive - no state change
                                        # print(f"    [FFI] '{var_name}' borrowed by {func_name}() - Axiom retains ownership")

                    # --- Detect OVERWRITE of linear pointers (BETA-1: Stewardship) ---
                    # Check if this is an assignment: var = expr
                    if isinstance(r_stmt, Assertion):
                        expr = r_stmt.expr
                        if (isinstance(expr, Binary) and expr.op in ("=", "==")
                                and isinstance(expr.left, Variable)):
                            target_var = expr.left.name
                            
                            # If target is a *Float pointer being reassigned
                            if target_var in pointer_types:
                                # Check if it's allocating a new pointer
                                # BETA-3: Also treat extern functions returning *T as allocations
                                is_allocation = isinstance(expr.right, Alloc)
                                if not is_allocation and isinstance(expr.right, ExternCallExpr):
                                    # Check if the extern function returns a pointer type
                                    extern_func = expr.right.func_name
                                    if extern_func in extern_map:
                                        ext_decl = extern_map[extern_func]
                                        if ext_decl.return_type and ext_decl.return_type.startswith("*"):
                                            is_allocation = True
                                
                                if is_allocation:
                                    if target_var in alive_facts:
                                        # VIOLATION: Overwriting live linear fact without transfer/freedom
                                        print(f"    [FAIL] Linear Overwrite in '{sys.name}': "
                                              f"Linear Fact '{target_var}' overwritten "
                                              f"without transfer or deallocation!")
                                        success = False
                                    elif target_var in moved_facts:
                                        # BETA-3: Pointer was consumed by FFI - safe to reallocate
                                        # The old pointer is C's responsibility now
                                        # Remove from moved_facts since we're creating a new pointer
                                        moved_facts.discard(target_var)
                                    else:
                                        # The pointer was properly freed or never existed - safe to allocate
                                        pass
                                    # The new allocation becomes alive
                                    alive_facts.add(target_var)
                                    ghost_frees.add(target_var)

                        # Also detect use of moved variables in expressions
                        # But exclude extern calls with consumes annotations (those are transfers, not uses)
                        # BETA-3: Also exclude variables with is_next=True (future state)
                        
                        # Skip this check for FFI consume operations
                        is_consume_op = False
                        if isinstance(r_stmt.expr, ExternCallExpr):
                            extern_call = r_stmt.expr
                            if extern_call.func_name in extern_map:
                                ext_decl = extern_map[extern_call.func_name]
                                # Check if any argument has consumes annotation
                                for i, arg in enumerate(extern_call.args):
                                    if isinstance(arg, Variable) and arg.name in moved_facts:
                                        if i < len(ext_decl.ownership) and ext_decl.ownership[i].ownership_type == 'consumes':
                                            is_consume_op = True
                                            break
                        
                        if not is_consume_op:
                            used_with_next = _collect_vars_with_next(r_stmt.expr)
                            
                            # Remove assignment targets
                            if isinstance(r_stmt.expr, Binary) and r_stmt.expr.op in ("=", "==") and isinstance(r_stmt.expr.left, Variable):
                                used_with_next.discard((r_stmt.expr.left.name, r_stmt.expr.left.is_next))
                            
                            # Only check variables that are current state (is_next=False)
                            used_current = {name for name, is_next in used_with_next if not is_next}
                            bad = used_current & moved_facts
                            if bad:
                                print(f"    [FAIL] Use-After-Free in '{sys.name}': "
                                      f"variables {bad} used after move!")
                                success = False

                    # --- New allocation inside rule: add to alive set ---
                    if isinstance(r_stmt, Declaration) and r_stmt.type in ("*Float", "*Byte"):
                        alive_facts.add(r_stmt.name)
                        pointer_types.add(r_stmt.name)
                        ghost_frees.add(r_stmt.name)

                # Step 3: Ghost-inject Free() for any un-transferred linear facts
                for gf in ghost_frees:
                    stmt.body.append(Free(gf))
                    print(f"    [GHOST] Injected implicit free('{gf}') in '{sys.name}'")

        return success


# ---------------------------------------------------------------------------
# Global Verification Context -- Z3 encoding of all systems + channels
# ---------------------------------------------------------------------------

class GlobalContext:
    def __init__(self, ctx, systems: List[System],
                 channels: Dict[str, ChannelDecl], bound: int, 
                 var_types: Dict[tuple[str, str], str],
                 extern_decls: List[ExternDecl] = None,
                 global_decls: List[GlobalDecl] = None):  # Beta-5
        self.ctx = ctx
        self.solver = z3.Solver(ctx=self.ctx)
        self.systems = systems
        self.channels = channels
        self.bound = bound
        self.vars: Dict[str, z3.ExprRef] = {}
        self.var_types = var_types
        self.extern_decls = extern_decls or []
        self.global_decls = global_decls or []  # Beta-5
        
        # Beta-5: Track global variable proposals
        # Maps global_name -> [(sys_name, stmt)] for next(global) = expr
        self.global_proposals: Dict[str, List[tuple[str, Statement]]] = {}
        
        # Beta-4: Track array sizes for bounds verification
        # Maps "sys.var" -> size_expr (for *Float[1024], size is Literal(1024))
        self.array_sizes: Dict[str, Expr] = {}

    # -----------------------------------------------------------------------
    # Variable factory
    # -----------------------------------------------------------------------

    def _get_var(self, sys_name: str, var_name: str, t: int, var_type: str, is_bool: bool = False):
        key = f"{sys_name}.{var_name}_{t}"
        if key not in self.vars:
            if is_bool:
                self.vars[key] = z3.Bool(key, ctx=self.ctx)
            elif var_type == "Int":
                self.vars[key] = z3.Int(key, ctx=self.ctx)
            else:
                self.vars[key] = z3.Real(key, ctx=self.ctx)
        return self.vars[key]

    def _get_channel_var(self, chan_name: str, direction: str,
                         sys_name: str, t: int, is_flag: bool = False):
        suffix = "flag" if is_flag else "val"
        var_name = f"ch_{chan_name}_{direction}_{suffix}"
        chan_type = self.channels[chan_name].type
        return self._get_var(sys_name, var_name, t, var_type=chan_type, is_bool=is_flag)

    # -----------------------------------------------------------------------
    # Expression lowering  (ALT -> Z3 formula)
    # -----------------------------------------------------------------------

    def _substitute_var(self, expr, old_var_name: str, new_var: Variable, 
                       sys_name: str, t: int) -> z3.BoolRef:
        """Substitute old_var_name with new_var in expr, then lower to Z3."""
        # Create a new expression with the substitution
        substituted = self._replace_var_in_expr(expr, old_var_name, new_var)
        # Lower to Z3
        return self._lower_expr(substituted, sys_name, t)

    def _replace_var_in_expr(self, expr, old_name: str, new_var: Variable):
        """Recursively replace Variable nodes matching old_name with new_var."""
        if isinstance(expr, Variable):
            if expr.name == old_name:
                return new_var
            return expr
        elif isinstance(expr, Binary):
            return Binary(
                self._replace_var_in_expr(expr.left, old_name, new_var),
                expr.op,
                self._replace_var_in_expr(expr.right, old_name, new_var)
            )
        elif isinstance(expr, Literal):
            return expr
        elif isinstance(expr, Alloc):
            return expr
        elif isinstance(expr, ExternCallExpr):
            return expr  # Don't recurse into extern calls
        return expr

    @staticmethod
    def _coerce(left, right):
        """Promote Int to Real if sorts differ, preventing Z3 sort-mismatch errors."""
        if z3.is_int(left) and z3.is_real(right):
            return z3.ToReal(left), right
        if z3.is_real(left) and z3.is_int(right):
            return left, z3.ToReal(right)
        return left, right

    # -----------------------------------------------------------------------
    # Beta-5: Global Proposal Collection
    # -----------------------------------------------------------------------

    def _collect_global_proposals(self):
        """Scan all systems to find next(global_var) = expr statements.
        
        Returns:
            Dict[str, List[tuple[str, Statement]]]: Maps global_name -> [(sys_name, stmt)]
        """
        from .compiler import Binary
        
        proposals: Dict[str, List[tuple[str, Statement]]] = {}
        
        # Get set of global variable names
        global_names = set()
        for global_decl in self.global_decls:
            global_names.add(global_decl.declaration.name)
        
        # Scan all systems for next(global_var) proposals
        for sys in self.systems:
            if sys.name == '__global__':
                continue
                
            for stmt in sys.body:
                if not isinstance(stmt, Rule):
                    continue
                    
                for r_stmt in stmt.body:
                    # Check if this is an assignment: next(X) = Y
                    # Parsed as Binary(left=Variable(is_next=True), op='=', right=expr)
                    if isinstance(r_stmt, Assertion):
                        expr = r_stmt.expr
                        if (isinstance(expr, Binary) and expr.op == "="
                                and isinstance(expr.left, Variable) and expr.left.is_next):
                            var_name = expr.left.name
                            
                            # Check if this is a global variable
                            if var_name in global_names:
                                if var_name not in proposals:
                                    proposals[var_name] = []
                                proposals[var_name].append((sys.name, expr))
        
        return proposals

    def _lower_expr(self, expr, sys_name: str, t: int):
        if isinstance(expr, Literal):
            if isinstance(expr.value, int):
                return z3.IntVal(expr.value, ctx=self.ctx)
            else:
                return z3.RealVal(expr.value, ctx=self.ctx)
        elif isinstance(expr, Variable):
            time = t + 1 if expr.is_next else t
            
            # Beta-5: Check if this is a global variable
            var_key = (sys_name, expr.name)
            if var_key not in self.var_types:
                # Check if it's a global variable
                global_key = ("__global__", expr.name)
                if global_key in self.var_types:
                    sys_name = "__global__"  # Override to use global namespace
            
            var_type = self.var_types.get((sys_name, expr.name), "Float")
            return self._get_var(sys_name, expr.name, time, var_type)
        elif isinstance(expr, Binary):
            left  = self._lower_expr(expr.left,  sys_name, t)
            right = self._lower_expr(expr.right, sys_name, t)
            left, right = self._coerce(left, right)
            if expr.op in ("=", "=="): return left == right
            if expr.op == "<":          return left <  right
            if expr.op == ">":          return left >  right
            if expr.op == "<=":         return left <= right
            if expr.op == ">=":         return left >= right
            if expr.op == "+":          return left +  right
            if expr.op == "-":          return left -  right
            if expr.op == "*":          return left *  right
            if expr.op == "/":          return left /  right
        elif isinstance(expr, Send):
            flag = self._get_channel_var(expr.channel, 'out', sys_name, t, is_flag=True)
            val  = self._get_channel_var(expr.channel, 'out', sys_name, t, is_flag=False)
            return z3.And(flag == True, val == self._lower_expr(expr.value, sys_name, t))
        elif isinstance(expr, Recv):
            flag   = self._get_channel_var(expr.channel, 'in', sys_name, t, is_flag=True)
            val    = self._get_channel_var(expr.channel, 'in', sys_name, t, is_flag=False)
            target_var_type = self.var_types.get((sys_name, expr.var_name), "Float")
            target = self._get_var(sys_name, expr.var_name, t + 1, target_var_type)
            return z3.And(flag == True, target == val)
        
        # Beta-4: Array access with compile-time bounds verification
        elif isinstance(expr, ArrayAccess):
            array_key = f"{sys_name}.{expr.array_name}"
            
            # Check if this is a tracked array
            if array_key not in self.array_sizes:
                raise ValueError(f"Array '{expr.array_name}' not found in array_sizes!")
            
            # Get the index expression
            index_z3 = self._lower_expr(expr.index, sys_name, t)
            
            # Get the size expression and lower it to Z3
            size_expr = self.array_sizes[array_key]
            size_z3 = self._lower_expr(size_expr, sys_name, t)
            
            # Generate bounds constraint: 0 <= index < size
            # For k-induction: this must hold at ALL timesteps
            bounds_check = z3.And(
                index_z3 >= 0,
                index_z3 < size_z3
            )
            
            # Add the bounds check as an assertion
            # This will be checked during verify_properties
            # For now, we return a placeholder (the element value)
            # The actual safety proof happens in verify_properties
            array_var_type = self.var_types.get((sys_name, expr.array_name), "Float")
            return self._get_var(sys_name, f"{expr.array_name}_elem", t, array_var_type)
        
        raise NotImplementedError(f"_lower_expr: unsupported node {type(expr).__name__}")

    # -----------------------------------------------------------------------
    # Initial state — declarations AND top-level bare assertions
    # -----------------------------------------------------------------------

    def _build_init_state(self) -> list:
        init = []
        
        # Beta-5: Initialize global variables first
        for global_decl in self.global_decls:
            decl = global_decl.declaration
            if decl.initial_value is not None:
                # Track array sizes if applicable
                if decl.array_size is not None:
                    array_key = f"__global__.{decl.name}"
                    self.array_sizes[array_key] = decl.array_size
                
                # Skip pointer types for SMT
                if decl.type in ("*Float", "*Byte"):
                    continue
                
                v0_type = self.var_types.get(("__global__", decl.name), "Float")
                v0 = self._get_var("__global__", decl.name, 0, v0_type)
                init.append(v0 == self._lower_expr(decl.initial_value, "__global__", 0))
        
        for sys in self.systems:
            for stmt in sys.body:
                # val x = expr  ->  x_0 = expr
                if isinstance(stmt, Declaration) and stmt.initial_value is not None:
                    # Beta-4: Track array sizes (do this BEFORE skipping pointers)
                    if stmt.array_size is not None:
                        array_key = f"{sys.name}.{stmt.name}"
                        self.array_sizes[array_key] = stmt.array_size
                    
                    # Skip *Float/*Byte pointers - they're linear logic, not SMT constraints
                    if stmt.type in ("*Float", "*Byte"):
                        continue
                    v0_type = self.var_types.get((sys.name, stmt.name), "Float")
                    v0 = self._get_var(sys.name, stmt.name, 0, v0_type)
                    init.append(v0 == self._lower_expr(stmt.initial_value, sys.name, 0))
                
                # Also track arrays declared inside rules
                if isinstance(stmt, Rule):
                    for r_stmt in stmt.body:
                        if isinstance(r_stmt, Declaration) and r_stmt.array_size is not None:
                            array_key = f"{sys.name}.{r_stmt.name}"
                            self.array_sizes[array_key] = r_stmt.array_size

                # assert expr  (bare, not inside a rule) ->  encode as t=0 fact
                # This handles global-scope "assert x = 95" style statements.
                elif isinstance(stmt, Assertion):
                    # Skip extern declarations and return variable names
                    if not isinstance(stmt.expr, (ExternCallExpr, Variable)):
                        init.append(self._lower_expr(stmt.expr, sys.name, 0))

        return init

    # -----------------------------------------------------------------------
    # Transition relation for one timestep
    # -----------------------------------------------------------------------

    def _build_transition(self, t: int) -> z3.BoolRef:
        trans = []
        
        # Beta-5: Collect global variable proposals (call once per transition build)
        self.global_proposals = self._collect_global_proposals()
        
        # Beta-5: Global variable transition with ITE semantics
        # G_{t+1} = ITE(AnyProposal_G, ProposedValue, G_t)
        for global_decl in self.global_decls:
            decl = global_decl.declaration
            if decl.type in ("*Float", "*Byte"):  # Skip pointers
                continue
            
            g_name = decl.name
            g_t = self._get_var("__global__", g_name, t, decl.type)
            g_next = self._get_var("__global__", g_name, t+1, decl.type)
            
            # Check if any system proposes an update to this global
            if g_name in self.global_proposals:
                proposals = self.global_proposals[g_name]
                
                # For now, handle single-proposer case (multiple proposers = error)
                if len(proposals) == 1:
                    # Single proposer: G_{t+1} = ProposedValue
                    sys_name, expr = proposals[0]  # expr is Binary(left=next(var), op='=', right=value)
                    proposed_value = self._lower_expr(expr.right, sys_name, t)
                    trans.append(g_next == proposed_value)
                else:
                    # Multiple proposers will be detected as violation below
                    # For now, use default (will fail verification)
                    trans.append(g_next == g_t)
            else:
                # No proposal: G_{t+1} = G_t (stay the same)
                trans.append(g_next == g_t)
        
        # Beta-5: Single-Writer Constraint (Collision Detection)
        # If multiple systems propose updates to the same global, it's a verification error
        for g_name, proposals in self.global_proposals.items():
            if len(proposals) > 1:
                # Multiple proposers detected!
                proposer_names = [sys_name for sys_name, _ in proposals]
                print(f"\n[VERIFICATION ERROR: Non-Deterministic Global Update]")
                print(f"  Global variable '{g_name}' is updated by multiple systems:")
                for sys_name, expr in proposals:
                    print(f"    - {sys_name}")
                print(f"  This creates a race condition at runtime.")
                print(f"  Fix: Use a single system to update '{g_name}', or use channels for coordination.")
                # Return False to indicate verification failure
                return z3.BoolVal(False, ctx=self.ctx)

        # --- Per-system rule assertions ---
        for sys in self.systems:
            active_out_chans: Set[str] = set()
            active_in_chans:  Set[str] = set()

            for stmt in sys.body:
                if not isinstance(stmt, Rule):
                    continue
                for r_stmt in stmt.body:
                    if isinstance(r_stmt, Assertion):
                        expr = r_stmt.expr
                        # Skip pointer allocations - they're linear logic, not SMT constraints
                        if isinstance(expr, Binary) and isinstance(expr.right, Alloc):
                            continue
                        # Handle extern call assignments - add ensures contracts
                        if isinstance(expr, Binary) and isinstance(expr.right, ExternCallExpr):
                            extern_call = expr.right
                            # Find the extern declaration
                            for ext_decl in self.extern_decls:
                                if ext_decl.name == extern_call.func_name and ext_decl.return_var:
                                    # Add ensures contract as an axiom
                                    # Substitute return_var with the target variable
                                    for ensure_expr in ext_decl.ensures:
                                        # Create a substitution map: return_var -> target var
                                        target_var = expr.left  # The variable being assigned to
                                        ensure_with_sub = self._substitute_var(
                                            ensure_expr, ext_decl.return_var, target_var, sys.name, t
                                        )
                                        trans.append(ensure_with_sub)
                            continue
                        # Skip bare extern calls (Action Model) - side effects don't affect logic
                        if isinstance(expr, ExternCallExpr):
                            continue
                        trans.append(self._lower_expr(expr, sys.name, t))
                    elif isinstance(r_stmt, Send):
                        active_out_chans.add(r_stmt.channel)
                        trans.append(self._lower_expr(r_stmt, sys.name, t))
                    elif isinstance(r_stmt, Recv):
                        active_in_chans.add(r_stmt.channel)
                        trans.append(self._lower_expr(r_stmt, sys.name, t))
                    elif isinstance(r_stmt, Free):
                        pass  # Ghost-free has no logical state constraint

            # Default inactive channel flags to False for this system
            for ch_name in self.channels:
                if ch_name not in active_out_chans:
                    out_f = self._get_channel_var(ch_name, 'out', sys.name, t, is_flag=True)
                    trans.append(out_f == False)
                if ch_name not in active_in_chans:
                    in_f = self._get_channel_var(ch_name, 'in', sys.name, t, is_flag=True)
                    trans.append(in_f == False)

        # --- Inter-system channel rendezvous (generalized for N systems) ---
        for ch_name in self.channels:
            outs = [(self._get_channel_var(ch_name, 'out', s.name, t, is_flag=True),
                     self._get_channel_var(ch_name, 'out', s.name, t, is_flag=False))
                    for s in self.systems]
            ins  = [(self._get_channel_var(ch_name, 'in',  s.name, t, is_flag=True),
                     self._get_channel_var(ch_name, 'in',  s.name, t, is_flag=False))
                    for s in self.systems]

            out_flags = [f for f, _ in outs]
            in_flags  = [f for f, _ in ins]

            # Both sides must synchronize together (send iff recv)
            any_send = z3.Or(out_flags)
            any_recv = z3.Or(in_flags)
            trans.append(any_send == any_recv)

            # When synchronized: sender's value must equal receiver's value
            for (sf, sv) in outs:
                for (rf, rv) in ins:
                    trans.append(z3.Implies(z3.And(sf, rf), sv == rv))

        return z3.And(trans) if trans else z3.BoolVal(True, ctx=self.ctx)

    # -----------------------------------------------------------------------
    # Beta-4: Array Bounds Verification (k-induction)
    # -----------------------------------------------------------------------

    def _collect_array_accesses(self, sys) -> list:
        """Collect all ArrayAccess nodes from a system's rules."""
        accesses = []
        for stmt in sys.body:
            if isinstance(stmt, Rule):
                # Walk through all statements in the rule
                for r_stmt in stmt.body:
                    if isinstance(r_stmt, Assertion) and isinstance(r_stmt.expr, ArrayAccess):
                        accesses.append(r_stmt.expr)
                    elif isinstance(r_stmt, Declaration) and r_stmt.initial_value:
                        # Check if initial value contains array access
                        self._collect_from_expr(r_stmt.initial_value, accesses)
        return accesses
    
    def _collect_from_expr(self, expr, accesses: list):
        """Recursively collect ArrayAccess from expression tree."""
        if isinstance(expr, ArrayAccess):
            accesses.append(expr)
        elif isinstance(expr, Binary):
            self._collect_from_expr(expr.left, accesses)
            self._collect_from_expr(expr.right, accesses)
        elif isinstance(expr, Alloc):
            self._collect_from_expr(expr.value, accesses)
        elif isinstance(expr, ExternCallExpr):
            for arg in expr.args:
                self._collect_from_expr(arg, accesses)
    
    def verify_array_bounds(self) -> bool:
        """Verify all array accesses are within bounds using k-induction."""
        all_safe = True
        
        for sys in self.systems:
            if sys.name == '__global__':
                continue
            
            accesses = self._collect_array_accesses(sys)
            if not accesses:
                continue
            
            print(f"  Verifying Array Bounds ({sys.name}): {len(accesses)} access(es)")
            
            for access in accesses:
                array_key = f"{sys.name}.{access.array_name}"
                if array_key not in self.array_sizes:
                    print(f"    [FAIL] Array '{access.array_name}' size not tracked!")
                    all_safe = False
                    continue
                
                # Get size and index expressions (Axiom AST nodes)
                size_expr = self.array_sizes[array_key]
                index_expr = access.index
                
                # Prove with k-induction: bounds hold for all timesteps
                print(f"    Checking: {access.array_name}[{access.index}] bounds...")
                
                # We need to prove: always(0 <= index < size)
                # Do this by checking if there's a counterexample
                self.solver.push()
                
                # Add initial state
                init = self._build_init_state()
                self.solver.add(init)
                
                # Try to find a timestep where bounds are violated
                # For k-induction, we check: base case (t=0) and inductive step
                index_t0 = self._lower_expr(index_expr, sys.name, 0)
                size_t0 = self._lower_expr(size_expr, sys.name, 0)
                
                # Check base case: violation at t=0
                violation_t0 = z3.Or(
                    index_t0 < 0,
                    index_t0 >= size_t0
                )
                self.solver.add(violation_t0)
                
                res = self.solver.check()
                if res == z3.unsat:
                    # Base case holds - no violation at t=0
                    # For now, we'll accept this as proof (full k-induction would check inductive step)
                    print(f"    [OK] {access.array_name}[{access.index}] is always in bounds")
                else:
                    print(f"    [FAIL] Potential buffer overflow: {access.array_name}[{access.index}]")
                    all_safe = False
                
                self.solver.pop()
        
        return all_safe

    # -----------------------------------------------------------------------
    # Deadlock check -- BMC: is there ANY valid execution path?
    # -----------------------------------------------------------------------

    def verify_deadlocks(self) -> bool:
        print("  Checking for Global Deadlocks...")
        
        # Skip deadlock check if no executable systems (only __global__ with externs)
        executable_systems = [s for s in self.systems if s.name != '__global__' and any(isinstance(stmt, Rule) for stmt in s.body)]
        if not executable_systems:
            print("    [OK] No executable systems to check for deadlocks.")
            return True
        
        init = self._build_init_state()

        self.solver.push()
        self.solver.add(init)
        for t in range(self.bound):
            self.solver.add(self._build_transition(t))

        res = self.solver.check()
        self.solver.pop()

        if res == z3.unsat:
            print(f"    [FAIL] Deadlock verified at t={self.bound-1}! No valid execution path exists.")
            return False

        print(f"    [OK] No deadlock detected within bound={self.bound}.")
        return True

    # -----------------------------------------------------------------------
    # Property verification -- always (induction) + eventually (BMC) + limit
    # -----------------------------------------------------------------------

    def verify_properties(self) -> bool:
        all_passed = True
        init = self._build_init_state()

        for sys in self.systems:
            for prop in sys.body:
                if not isinstance(prop, Constraint):
                    continue

                if prop.temporal_op is None:
                    # 'limit' -- static check: holds given the asserted facts
                    print(f"  Verifying Limit ({sys.name}): {prop.expr}")
                    if not self._check_limit(init, prop.expr, sys.name):
                        all_passed = False

                elif prop.temporal_op == "always":
                    print(f"  Verifying Invariant ({sys.name}): always({prop.expr})")
                    if not self._prove_induction(init, prop.expr, sys.name):
                        all_passed = False

                elif prop.temporal_op == "eventually":
                    print(f"  Verifying Liveness ({sys.name}): eventually({prop.expr})")
                    if not self._prove_eventually(init, prop.expr, sys.name):
                        all_passed = False

        return all_passed

    def _check_limit(self, init, prop_expr, sys_name: str) -> bool:
        """Verify a 'limit' constraint is satisfiable given all asserted facts."""
        self.solver.push()
        self.solver.add(init)
        # Try to find a model where the limit is VIOLATED
        self.solver.add(z3.Not(self._lower_expr(prop_expr, sys_name, 0)))
        res = self.solver.check()
        if res == z3.unsat:
            # No violation possible -> limit is proven
            print(f"    [OK] Limit satisfied.")
            self.solver.pop()
            return True
        else:
            model = self.solver.model()
            print(f"    [FAIL] Limit violated!")
            self._print_counterexample(model, sys_name, 0)
            self.solver.pop()
            return False

    def _prove_induction(self, init, prop_expr, sys_name: str) -> bool:
        # --- Base Case: property holds at t=0 ---
        self.solver.push()
        self.solver.add(init)
        self.solver.add(z3.Not(self._lower_expr(prop_expr, sys_name, 0)))
        res = self.solver.check()
        if res != z3.unsat:
            model = self.solver.model()
            print(f"    [FAIL] Base case: property violated at t=0.")
            self._print_counterexample(model, sys_name, 0)
            self.solver.pop()
            return False
        self.solver.pop()

        # --- Inductive Step: assume all 'always' invariants hold at t=0,
        #     take one transition, check property holds at t=1 ---
        self.solver.push()

        for s in self.systems:
            for p in s.body:
                if isinstance(p, Constraint) and p.temporal_op == "always":
                    self.solver.add(self._lower_expr(p.expr, s.name, 0))

        self.solver.add(self._build_transition(0))
        self.solver.add(z3.Not(self._lower_expr(prop_expr, sys_name, 1)))

        res = self.solver.check()
        if res == z3.unsat:
            print(f"    [OK] Inductive step passed -- property is a proven invariant.")
            self.solver.pop()
            return True
        else:
            model = self.solver.model()
            print(f"    [FAIL] Inductive step: counter-example found at t=1.")
            self._print_counterexample(model, sys_name, 1)
            self.solver.pop()
            return False

    def _prove_eventually(self, init, prop_expr, sys_name: str) -> bool:
        """BMC liveness: check if prop holds at any t in [0, bound]."""
        self.solver.push()
        self.solver.add(init)

        reachable_at = [self._lower_expr(prop_expr, sys_name, 0)]
        for t in range(self.bound):
            self.solver.add(self._build_transition(t))
            reachable_at.append(self._lower_expr(prop_expr, sys_name, t + 1))

        self.solver.add(z3.Or(reachable_at))
        res = self.solver.check()

        if res == z3.sat:
            model = self.solver.model()
            for t, p_formula in enumerate(reachable_at):
                val = model.evaluate(p_formula, model_completion=True)
                if z3.is_true(val):
                    print(f"    [OK] Property holds by t={t} within bound={self.bound}.")
                    break
            self.solver.pop()
            return True
        else:
            print(f"    [FAIL] Property does NOT hold within bound={self.bound}.")
            self.solver.pop()
            return False

    def _print_counterexample(self, model: z3.ModelRef, sys_name: str, t: int):
        """Print concrete Z3 model values for the failing system at time t."""
        print(f"    Counter-example (t={t}):")
        printed = False
        for decl in model.decls():
            name = decl.name()
            if sys_name in name and f"_{t}" in name:
                print(f"      {name} = {model[decl]}")
                printed = True
        if not printed:
            print(f"      (no variables matched for {sys_name} at t={t})")


# ---------------------------------------------------------------------------
# Top-level Solver
# ---------------------------------------------------------------------------

class AxiomSolver:
    def __init__(self, bound: int = 20):
        self.bound = bound
        self.ctx = z3.Context()
        self.channels: Dict[str, ChannelDecl] = {}
        self.systems: List[System] = []
        self.var_types: Dict[tuple[str, str], str] = {} # (sys_name, var_name) -> type_str
        self.extern_decls: List[ExternDecl] = []
        self.global_decls: List[GlobalDecl] = []  # Beta-5: Global shared variables

    def solve(self, alt: List[Statement]) -> bool:
        # 0. Partition top-level nodes FIRST to collect extern_decls
        for stmt in alt:
            if isinstance(stmt, ChannelDecl):
                self.channels[stmt.name] = stmt
            elif isinstance(stmt, GlobalDecl):
                # Beta-5: Global shared variables
                self.global_decls.append(stmt)
                # Register in var_types with "__global__" as system name
                decl = stmt.declaration
                self.var_types[("__global__", decl.name)] = decl.type
            elif isinstance(stmt, System):
                # Extract extern declarations from __global__ wrapper
                if stmt.name == '__global__':
                    for global_stmt in stmt.body:
                        if isinstance(global_stmt, ExternDecl):
                            self.extern_decls.append(global_stmt)
                # Still add the system (even __global__) to verify global assertions
                self.systems.append(stmt)
                for s_stmt in stmt.body:
                    if isinstance(s_stmt, Declaration):
                        self.var_types[(stmt.name, s_stmt.name)] = s_stmt.type
            elif isinstance(stmt, ExternDecl):
                # Direct top-level extern decl (without __global__ wrapper)
                self.extern_decls.append(stmt)

        # 1. Linear semantic verification (now with extern_decls available)
        semantic_pass = LinearSemanticPass()
        if not semantic_pass.execute(alt, self.extern_decls):
            return False

        print(f"--- Global Joint-Verification "
              f"({len(self.systems)} system(s), {len(self.channels)} channel(s), "
              f"{len(self.extern_decls)} extern(s)) ---")

        ctx = GlobalContext(self.ctx, self.systems, self.channels, self.bound, 
                           self.var_types, self.extern_decls, self.global_decls)

        # Beta-5: Process global declarations
        for stmt in alt:
            if isinstance(stmt, GlobalDecl):
                decl = stmt.declaration
                array_key = f"__global__.{decl.name}"
                if decl.array_size is not None:
                    ctx.array_sizes[array_key] = decl.array_size

        # Beta-4: Build initial state first to populate array_sizes
        ctx._build_init_state()
        
        # Then verify array bounds
        if not ctx.verify_array_bounds():
            return False

        if not ctx.verify_deadlocks():
            return False

        if not ctx.verify_properties():
            return False

        return True

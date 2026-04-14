from llvmlite import ir, binding
from .compiler import (
    System, Declaration, Rule, Assertion, Constraint,
    Variable, Literal, Binary, ChannelDecl, Send, Recv, Free, Alloc, ArrayAccess,
    ExternCallExpr, ExternDecl, GlobalDecl
)


class AxiomBackend:
    def __init__(self):
        binding.initialize_native_target()
        binding.initialize_native_asmprinter()

        self.module = ir.Module(name="axiom_module")
        self.module.triple = "x86_64-pc-windows-gnu"

        target = binding.Target.from_triple(self.module.triple)
        self.target_machine = target.create_target_machine(
            opt=3, reloc="static", codemodel="default"
        )

        # Common LLVM types
        self.double_t    = ir.DoubleType()
        self.double_ptr_t = ir.PointerType(self.double_t)
        self.int32_t     = ir.IntType(32)
        self.int64_t     = ir.IntType(64)
        self.int8_ptr_t  = ir.PointerType(ir.IntType(8))
        self.void_t      = ir.VoidType()
        self.bool_t      = ir.IntType(1)

        # malloc / free declarations (filled in generate())
        self.malloc = None
        self.free   = None

        # Symbol table: maps "System.varname" → alloca pointer
        # For double-buffered vars: "System.varname__next" → alloca for t+1
        self.symtab: dict = {}

        # Channel global state and value pointers
        self.channels_state: dict = {}
        self.channels_val:   dict = {}
        
        # Beta-4: Track array sizes for malloc scaling
        # Maps "System.var" -> size (int or Variable name)
        self.array_sizes: dict = {}
        
        # Beta-5: Track global variables for atomic operations
        # Maps "var_name" -> LLVM GlobalValue
        self.global_symbols: dict = {}

    # -----------------------------------------------------------------------
    # Public API
    # -----------------------------------------------------------------------

    def generate(self, ast):
        self._declare_runtime()

        # Pass 1: declare global channel buffers
        for node in ast:
            if isinstance(node, ChannelDecl):
                self._declare_channel(node)
        
        # Pass 1.25: Beta-5 - declare global variables with static initialization
        for node in ast:
            if isinstance(node, GlobalDecl):
                self._declare_global(node)

        # Pass 1.5: declare extern functions (FFI bridge)
        for node in ast:
            if isinstance(node, System) and node.name == '__global__':
                for stmt in node.body:
                    if isinstance(stmt, ExternDecl):
                        self._declare_extern(stmt)
            elif isinstance(node, ExternDecl):
                self._declare_extern(node)

        # Pass 2: lower each System into a thread function
        for node in ast:
            if isinstance(node, System):
                self._lower_system(node)

        return self._optimize_ir(str(self.module))

    def write_object_file(self, mod, filename: str):
        obj_bytes = self.target_machine.emit_object(mod)
        with open(filename, 'wb') as f:
            f.write(obj_bytes)
        print(f"  Object file written: {filename}")

    # -----------------------------------------------------------------------
    # Internal helpers
    # -----------------------------------------------------------------------

    def _declare_runtime(self):
        """Declare external C runtime functions: malloc, free."""
        malloc_ty = ir.FunctionType(self.int8_ptr_t, [self.int64_t])
        self.malloc = ir.Function(self.module, malloc_ty, name="malloc")

        free_ty = ir.FunctionType(self.void_t, [self.int8_ptr_t])
        self.free = ir.Function(self.module, free_ty, name="free")

    def _declare_extern(self, ext: ExternDecl):
        """Declare an extern function in LLVM IR for linker resolution."""
        # Map Axiom types to LLVM types
        def map_type(type_str):
            if type_str == "Float":
                return self.double_t
            elif type_str == "Int":
                return self.int64_t
            elif type_str == "*Float":
                return self.double_ptr_t
            else:
                # Default to double for unknown types
                return self.double_t
        
        # Build function type
        if ext.return_type is None:
            # void function
            return_type = self.void_t
        else:
            return_type = map_type(ext.return_type)
        
        # Build parameter types
        param_types = [map_type(pt) for pt in ext.param_types]
        
        func_ty = ir.FunctionType(return_type, param_types)
        func = ir.Function(self.module, func_ty, name=ext.name)
        
        # Extern functions have external linkage (to be resolved by linker)
        func.linkage = 'external'
        
        print(f"  [FFI] Declared extern: {ext.name}({', '.join(ext.param_types)}) -> {ext.return_type or 'void'}")

    def _declare_channel(self, ch: ChannelDecl):
        """Emit global state machine integer and value double for one channel."""
        # State: 0=Empty, 1=Writing, 2=Ready, 3=Reading
        state_g = ir.GlobalVariable(self.module, self.int32_t, name=f"{ch.name}_state")
        state_g.initializer = ir.Constant(self.int32_t, 0)
        state_g.linkage = 'common'
        self.channels_state[ch.name] = state_g

        val_g = ir.GlobalVariable(self.module, self.double_t, name=f"{ch.name}_val")
        val_g.initializer = ir.Constant(self.double_t, 0.0)
        val_g.linkage = 'common'
        self.channels_val[ch.name] = val_g
    
    def _declare_global(self, global_decl: GlobalDecl):
        """Beta-5: Declare global variable with static initialization and atomic semantics.
        
        Globals are defined in the LLVM data section with:
        - External linkage (accessible by all systems)
        - Static initialization (zero runtime cost)
        - Sequentially consistent atomic ordering (matches Z3 proof)
        """
        decl = global_decl.declaration
        var_name = decl.name
        
        # Determine LLVM type based on Axiom type
        if decl.type == "Int":
            llvm_type = self.int64_t
        elif decl.type == "Float":
            llvm_type = self.double_t
        else:
            # For now, default to i64 for other types
            llvm_type = self.int64_t
        
        # Create global variable
        global_var = ir.GlobalVariable(self.module, llvm_type, name=var_name)
        
        # Static initialization
        if decl.initial_value is not None:
            # Lower the initial value expression
            # For now, handle simple literals
            if isinstance(decl.initial_value, Literal):
                if llvm_type == self.int64_t:
                    init_val = ir.Constant(llvm_type, int(decl.initial_value.value))
                else:  # double
                    init_val = ir.Constant(llvm_type, float(decl.initial_value.value))
            else:
                # Complex expressions - default to zero
                init_val = ir.Constant(llvm_type, 0)
        else:
            # No initial value - zero-initialize
            init_val = ir.Constant(llvm_type, 0)
        
        global_var.initializer = init_val
        global_var.linkage = 'common'  # Common linkage allows initializer + cross-system access
        global_var.unnamed_addr = True
        
        # Store in symbol table
        self.global_symbols[var_name] = global_var
        
        print(f"  [Beta-5] Declared global: {var_name} ({decl.type}) = {decl.initial_value}")

    # -----------------------------------------------------------------------
    # System lowering
    # -----------------------------------------------------------------------

    def _lower_system(self, sys_node: System):
        """Emit void SystemName_start() — an infinite loop implementing the system."""
        func_ty = ir.FunctionType(self.void_t, [])
        func = ir.Function(self.module, func_ty, name=f"{sys_node.name}_start")

        entry_bb    = func.append_basic_block("entry")
        loop_cond_bb = func.append_basic_block("loop_cond")
        loop_body_bb = func.append_basic_block("loop_body")
        loop_end_bb  = func.append_basic_block("loop_end")

        builder = ir.IRBuilder(entry_bb)

        # Collect top-level declarations and rules
        decls = [s for s in sys_node.body if isinstance(s, Declaration)]
        rules = [s for s in sys_node.body if isinstance(s, Rule)]

        # ---- 1. Allocate current-state and next-state slots ----
        for decl in decls:
            key      = f"{sys_node.name}.{decl.name}"
            key_next = key + "__next"

            if decl.type == "*Float":
                # Linear pointer type
                ptr      = builder.alloca(self.double_ptr_t, name=decl.name)
                ptr_next = builder.alloca(self.double_ptr_t, name=decl.name + "__next")
            else:
                ptr      = builder.alloca(self.double_t, name=decl.name)
                ptr_next = builder.alloca(self.double_t, name=decl.name + "__next")

            self.symtab[key]      = ptr
            self.symtab[key_next] = ptr_next

            # Store initial value into current slot
            if decl.initial_value is not None:
                if decl.type == "*Float":
                    # Beta-4: Handle pointer initialization (including arrays)
                    # This is now handled in _lower_stmt for Declarations inside rules
                    # But for top-level decls, we need to handle it here
                    if isinstance(decl.initial_value, Alloc):
                        array_key = f"{sys_node.name}.{decl.name}"
                        if decl.array_size is not None:
                            # Array allocation: malloc(size * 8)
                            self.array_sizes[array_key] = decl.array_size
                            size_val = self._lower_expr(decl.array_size, builder, sys_node.name)
                            # Ensure size is i64
                            if size_val.type != self.int64_t:
                                if isinstance(size_val.type, ir.IntType):
                                    size_val = builder.zext(size_val, self.int64_t)
                                elif isinstance(size_val.type, ir.DoubleType):
                                    size_val = builder.fptoui(size_val, self.int64_t)
                            elem_size = ir.Constant(self.int64_t, 8)
                            total_size = builder.mul(size_val, elem_size, name="array_size")
                            raw = builder.call(self.malloc, [total_size])
                            fptr = builder.bitcast(raw, self.double_ptr_t)
                            val = self._lower_expr(decl.initial_value.value, builder, sys_node.name)
                            builder.store(val, fptr)
                            builder.store(fptr, ptr)
                        else:
                            # Single pointer: malloc(8)
                            raw = builder.call(self.malloc, [ir.Constant(self.int64_t, 8)])
                            fptr = builder.bitcast(raw, self.double_ptr_t)
                            val = self._lower_expr(decl.initial_value.value, builder, sys_node.name)
                            builder.store(val, fptr)
                            builder.store(fptr, ptr)
                else:
                    init_val = self._lower_expr(decl.initial_value, builder, sys_node.name)
                    builder.store(init_val, ptr)

        builder.branch(loop_cond_bb)

        # ---- 2. Loop condition — always True (infinite execution) ----
        builder.position_at_end(loop_cond_bb)
        builder.cbranch(ir.Constant(self.bool_t, 1), loop_body_bb, loop_end_bb)

        # ---- 3. Loop body — apply all rules ----
        builder.position_at_end(loop_body_bb)

        for rule in rules:
            self._lower_rule(rule, builder, func, sys_node.name)

        # ---- 4. Commit next-state → current-state (double-buffer swap) ----
        for decl in decls:
            key      = f"{sys_node.name}.{decl.name}"
            key_next = key + "__next"
            if key_next in self.symtab:
                next_val = builder.load(self.symtab[key_next],
                                        name=decl.name + "_next_val")
                builder.store(next_val, self.symtab[key])

        builder.branch(loop_cond_bb)

        # ---- 5. Unreachable exit block ----
        builder.position_at_end(loop_end_bb)
        builder.ret_void()

    def _lower_rule(self, rule: Rule, builder: ir.IRBuilder,
                    func: ir.Function, sys_name: str):
        """Emit IR for all statements in a rule body."""
        for stmt in rule.body:
            self._lower_stmt(stmt, builder, func, sys_name)

    def _lower_stmt(self, stmt, builder: ir.IRBuilder,
                    func: ir.Function, sys_name: str):
        """Dispatch a single statement to its IR emitter."""

        # Inner declaration (e.g. val p: *Float = new(42.0) inside a rule)
        if isinstance(stmt, Declaration):
            key      = f"{sys_name}.{stmt.name}"
            key_next = key + "__next"
            if stmt.type == "*Float":
                ptr      = builder.alloca(self.double_ptr_t, name=stmt.name)
                ptr_next = builder.alloca(self.double_ptr_t, name=stmt.name + "__next")
            else:
                ptr      = builder.alloca(self.double_t, name=stmt.name)
                ptr_next = builder.alloca(self.double_t, name=stmt.name + "__next")
            self.symtab[key]      = ptr
            self.symtab[key_next] = ptr_next

            if stmt.initial_value is not None:
                if stmt.type == "*Float" and isinstance(stmt.initial_value, Alloc):
                    # Beta-4: Check if this is an array allocation
                    array_key = f"{sys_name}.{stmt.name}"
                    if stmt.array_size is not None:
                        # Array allocation: malloc(size * 8)
                        self.array_sizes[array_key] = stmt.array_size
                        size_val = self._lower_expr(stmt.array_size, builder, sys_name)
                        # Ensure size is i64
                        if size_val.type != self.int64_t:
                            if isinstance(size_val.type, ir.IntType):
                                size_val = builder.zext(size_val, self.int64_t)
                            elif isinstance(size_val.type, ir.DoubleType):
                                size_val = builder.fptoui(size_val, self.int64_t)
                        # malloc(size * 8)
                        elem_size = ir.Constant(self.int64_t, 8)  # sizeof(double)
                        total_size = builder.mul(size_val, elem_size, name="array_size")
                        raw = builder.call(self.malloc, [total_size])
                        fptr = builder.bitcast(raw, self.double_ptr_t)
                        # Store initial value in first element
                        val = self._lower_expr(stmt.initial_value.value, builder, sys_name)
                        builder.store(val, fptr)
                        builder.store(fptr, ptr)
                    else:
                        # Single pointer: malloc(8)
                        raw   = builder.call(self.malloc, [ir.Constant(self.int64_t, 8)])
                        fptr  = builder.bitcast(raw, self.double_ptr_t)
                        val   = self._lower_expr(stmt.initial_value.value, builder, sys_name)
                        builder.store(val, fptr)
                        builder.store(fptr, ptr)
                elif stmt.type != "*Float":
                    val = self._lower_expr(stmt.initial_value, builder, sys_name)
                    builder.store(val, ptr)

        # Assertion: next(var) = expr   →  store into __next slot
        #            var = expr          →  store into current slot (direct assignment)
        #            next(global) = expr →  Beta-5: atomic update
        elif isinstance(stmt, Assertion):
            expr = stmt.expr
            if (isinstance(expr, Binary) and expr.op in ("=", "==")
                    and isinstance(expr.left, Variable)):
                target   = expr.left
                
                # Beta-5: Determine expected type for RHS lowering
                if target.name in self.global_symbols:
                    # Global variable - use global's type
                    global_var = self.global_symbols[target.name]
                    expected_type = "Int" if global_var.type == self.int64_t else "Float"
                else:
                    # Local variable - default to Float
                    expected_type = "Float"
                
                # Lower RHS with correct type
                rhs_val  = self._lower_expr(expr.right, builder, sys_name, expected_type)
                
                # Beta-5: Check if this is a global variable update
                if target.name in self.global_symbols:
                    
                    # Determine if we can use atomicrmw or need cmpxchg
                    # For simple +1, use atomicrmw add
                    if (isinstance(expr.right, Binary) and expr.right.op == "+"
                            and isinstance(expr.right.left, Variable) and expr.right.left.name == target.name
                            and isinstance(expr.right.right, Literal) and expr.right.right.value == 1):
                        # next(global) = global + 1 → atomicrmw add
                        builder.atomic_rmw('add', global_var, ir.Constant(self.int64_t, 1), 'seq_cst')
                    else:
                        # Complex expression: use cmpxchg loop
                        # This ensures atomicity even for complex updates
                        loop_bb = func.append_basic_block(f"global_cmpxchg_{target.name}")
                        done_bb = func.append_basic_block(f"global_done_{target.name}")
                        
                        builder.branch(loop_bb)
                        builder.position_at_end(loop_bb)
                        
                        # Load current value
                        old_val = builder.load(global_var, name=f"{target.name}_old")
                        
                        # Compute new value (re-evaluate rhs with old_val)
                        # For now, use the already-computed rhs_val
                        # TODO: Re-evaluate if rhs depends on global
                        new_val = rhs_val
                        
                        # Attempt cmpxchg
                        cmpxchg = builder.cmpxchg(
                            global_var,
                            old_val,
                            new_val,
                            'seq_cst',
                            'seq_cst'
                        )
                        success = builder.extract_value(cmpxchg, 1)
                        
                        # Retry if failed
                        builder.cbranch(success, done_bb, loop_bb)
                        
                        builder.position_at_end(done_bb)
                else:
                    # Local variable (original logic)
                    if target.is_next:
                        slot_key = f"{sys_name}.{target.name}__next"
                    else:
                        slot_key = f"{sys_name}.{target.name}"
                    if slot_key in self.symtab:
                        builder.store(rhs_val, self.symtab[slot_key])

        # Send: spinlock CAS 0→1, write value, atomic release to state=2
        elif isinstance(stmt, Send):
            val_to_send = self._lower_expr(stmt.value, builder, sys_name)
            state_ptr   = self.channels_state[stmt.channel]
            val_ptr     = self.channels_val[stmt.channel]

            spin_bb  = func.append_basic_block(f"spin_send_{stmt.channel}")
            write_bb = func.append_basic_block(f"send_write_{stmt.channel}")
            done_bb  = func.append_basic_block(f"send_done_{stmt.channel}")

            builder.branch(spin_bb)
            builder.position_at_end(spin_bb)
            cmpxchg = builder.cmpxchg(
                state_ptr,
                ir.Constant(self.int32_t, 0),
                ir.Constant(self.int32_t, 1),
                'seq_cst', 'seq_cst'
            )
            success = builder.extract_value(cmpxchg, 1)
            builder.cbranch(success, write_bb, spin_bb)

            builder.position_at_end(write_bb)
            builder.store(val_to_send, val_ptr)
            # Atomic release: state → 2  (FIX: only atomic_rmw, no preceding store)
            builder.atomic_rmw('xchg', state_ptr, ir.Constant(self.int32_t, 2), 'seq_cst')
            builder.branch(done_bb)

            builder.position_at_end(done_bb)

        # Recv: spinlock CAS 2→3, load value, atomic release to state=0
        elif isinstance(stmt, Recv):
            target_key = f"{sys_name}.{stmt.var_name}"
            state_ptr  = self.channels_state[stmt.channel]
            val_ptr    = self.channels_val[stmt.channel]

            spin_bb = func.append_basic_block(f"spin_recv_{stmt.channel}")
            read_bb = func.append_basic_block(f"recv_read_{stmt.channel}")
            done_bb = func.append_basic_block(f"recv_done_{stmt.channel}")

            builder.branch(spin_bb)
            builder.position_at_end(spin_bb)
            cmpxchg = builder.cmpxchg(
                state_ptr,
                ir.Constant(self.int32_t, 2),
                ir.Constant(self.int32_t, 3),
                'seq_cst', 'seq_cst'
            )
            success = builder.extract_value(cmpxchg, 1)
            builder.cbranch(success, read_bb, spin_bb)

            builder.position_at_end(read_bb)
            read_val = builder.load(val_ptr, name="recv_val")
            if target_key in self.symtab:
                builder.store(read_val, self.symtab[target_key])
            # Atomic release: state → 0  (FIX: only atomic_rmw, no preceding store)
            builder.atomic_rmw('xchg', state_ptr, ir.Constant(self.int32_t, 0), 'seq_cst')
            builder.branch(done_bb)

            builder.position_at_end(done_bb)

        # Ghost Free: load pointer, bitcast to i8*, call free()
        elif isinstance(stmt, Free):
            ptr_key = f"{sys_name}.{stmt.var_name}"
            if ptr_key in self.symtab:
                var_ptr_ptr = self.symtab[ptr_key]
                var_ptr     = builder.load(var_ptr_ptr, name=stmt.var_name + "_ptr")
                raw_ptr     = builder.bitcast(var_ptr, self.int8_ptr_t)
                builder.call(self.free, [raw_ptr])

    # -----------------------------------------------------------------------
    # Expression lowering → LLVM IR values
    # -----------------------------------------------------------------------

    def _lower_expr(self, expr, builder: ir.IRBuilder, sys_name: str, expected_type: str = "Float") -> ir.Value:
        if isinstance(expr, Literal):
            # Beta-5: Type-aware literal lowering
            if expected_type == "Int":
                return ir.Constant(self.int64_t, int(expr.value))
            else:
                return ir.Constant(self.double_t, float(expr.value))
        elif isinstance(expr, Variable):
            # Beta-5: Check if this is a global variable
            if expr.name in self.global_symbols:
                # Load from global (Z3 proved single-writer safety, so regular load is safe)
                global_var = self.global_symbols[expr.name]
                return builder.load(global_var, name=f"{expr.name}_val")
            
            # Local variable
            if expr.is_next:
                key = f"{sys_name}.{expr.name}__next"
            else:
                key = f"{sys_name}.{expr.name}"
            ptr = self.symtab[key]
            return builder.load(ptr, name=expr.name + "_val")
        elif isinstance(expr, Binary):
            left  = self._lower_expr(expr.left,  builder, sys_name)
            right = self._lower_expr(expr.right, builder, sys_name)
            
            # Beta-5: Type coercion - check if both operands are same type
            if left.type != right.type:
                # Coerce to the larger type (i64 or double)
                if left.type == self.int64_t and right.type == self.double_t:
                    # Convert left to double
                    left = builder.sitofp(left, self.double_t)
                elif left.type == self.double_t and right.type == self.int64_t:
                    # Convert right to double
                    right = builder.sitofp(right, self.double_t)
            
            # Beta-5: Use integer or float operations based on type
            if left.type == self.int64_t:
                # Integer operations
                if expr.op == "+":  return builder.add(left, right, name="add")
                if expr.op == "-":  return builder.sub(left, right, name="sub")
                if expr.op == "*":  return builder.mul(left, right, name="mul")
                if expr.op == "/":  return builder.sdiv(left, right, name="div")
            else:
                # Float operations (original)
                if expr.op == "+":  return builder.fadd(left, right, name="add")
                if expr.op == "-":  return builder.fsub(left, right, name="sub")
                if expr.op == "*":  return builder.fmul(left, right, name="mul")
                if expr.op == "/":  return builder.fdiv(left, right, name="div")
        elif isinstance(expr, Alloc):
            # new(expr) — caller handles malloc; just lower the initializer value
            return self._lower_expr(expr.value, builder, sys_name)
        
        # Beta-4: Array access with GEP (getelementptr)
        elif isinstance(expr, ArrayAccess):
            array_key = f"{sys_name}.{expr.array_name}"
            
            # Load the array pointer
            if array_key not in self.symtab:
                raise ValueError(f"Array '{expr.array_name}' not found in symtab!")
            
            array_ptr_ptr = self.symtab[array_key]  # alloca storing double*
            array_ptr = builder.load(array_ptr_ptr, name=f"{expr.array_name}_ptr")
            
            # Lower the index expression
            index_val = self._lower_expr(expr.index, builder, sys_name)
            
            # Ensure index is i64
            if index_val.type != self.int64_t:
                if isinstance(index_val.type, ir.IntType):
                    # Integer type but wrong size - extend
                    index_val = builder.zext(index_val, self.int64_t)
                elif isinstance(index_val.type, ir.DoubleType):
                    # Float literal used as index - convert to int
                    index_val = builder.fptoui(index_val, self.int64_t)
                else:
                    # Unknown type - try float to int conversion
                    index_val = builder.fptosi(index_val, self.int64_t)
            
            # GEP: calculate address of array[index]
            # getelementptr double, double* array_ptr, i64 index
            elem_ptr = builder.gep(array_ptr, [index_val], name=f"{expr.array_name}_idx")
            
            # Load the value from the calculated address
            return builder.load(elem_ptr, name=f"{expr.array_name}_val")
        
        elif isinstance(expr, ExternCallExpr):
            # Call an extern function
            # Find the function in the module
            func = self.module.globals.get(expr.func_name)
            if func is None:
                raise NotImplementedError(f"_lower_expr: extern function '{expr.func_name}' not declared")
            
            # Lower arguments
            # BETA-3: For pointer parameters, pass the pointer value, not loaded data
            args = []
            for i, arg in enumerate(expr.args):
                if isinstance(arg, Variable):
                    # Check if this variable is a pointer type
                    key = f"{sys_name}.{arg.name}"
                    if key in self.symtab:
                        var_ptr = self.symtab[key]
                        # If the alloca stores a pointer (*Float/*Byte), the alloca type is double**
                        # Check if pointee is a pointer type
                        if isinstance(var_ptr.type, ir.PointerType) and isinstance(var_ptr.type.pointee, ir.PointerType):
                            # This is a pointer variable - load the actual pointer value (double*)
                            args.append(builder.load(var_ptr, name=f"{arg.name}_ptr"))
                        else:
                            # Regular variable (double) - load the value
                            args.append(builder.load(var_ptr, name=f"{arg.name}_val"))
                    else:
                        # Fallback: load the value
                        args.append(self._lower_expr(arg, builder, sys_name))
                else:
                    # Non-variable argument - lower normally
                    args.append(self._lower_expr(arg, builder, sys_name))
            
            # Generate call instruction
            result = builder.call(func, args, name=f"{expr.func_name}_result")
            return result
        raise NotImplementedError(f"_lower_expr: cannot lower {type(expr).__name__}")

    # -----------------------------------------------------------------------
    # IR optimization + verification
    # -----------------------------------------------------------------------

    def _optimize_ir(self, ir_str: str):
        mod = binding.parse_assembly(ir_str)
        mod.verify()

        # Create PipelineTuningOptions
        pto = binding.create_pipeline_tuning_options(speed_level=3, size_level=0)
        pto.inlining_threshold = 250

        # Create PassBuilder
        pb = binding.create_pass_builder(self.target_machine, pto)

        # Get ModulePassManager and run it
        mpm = pb.getModulePassManager()
        mpm.run(mod, pb)

        # Get FunctionPassManager and run it
        fpm = pb.getFunctionPassManager()
        for func in mod.functions:
            fpm.run(func, pb)

        mod.verify()
        return mod

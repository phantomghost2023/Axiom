import sys
sys.path.insert(0, '.')

from src.backend import AxiomBackend
from src.compiler import GlobalDecl, Declaration, Literal, System, Rule, Assertion, Binary, Variable

backend = AxiomBackend()

# Global declaration
glob = GlobalDecl(Declaration('counter', 'Int', Literal(0)))

# System with local variable
local_decl = Declaration('local_count', 'Int', Literal(0))
stmt1 = Assertion(Binary(Variable('local_count', is_next=True), '=', Binary(Variable('local_count'), '+', Literal(1))))
stmt2 = Assertion(Binary(Variable('counter', is_next=True), '=', Binary(Variable('counter'), '+', Literal(1))))
sys_node = System('CounterSystem', [local_decl, Rule('step', [stmt1, stmt2])])

# Generate
mod = backend.generate([glob, sys_node])

print('SUCCESS!')
print(f'Module:\n{mod}')

# Write to file
with open('test_global.ll', 'w') as f:
    f.write(str(mod))
print('File written to test_global.ll')

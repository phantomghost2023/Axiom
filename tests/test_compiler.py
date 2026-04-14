"""
tests/test_compiler.py — pytest unit tests for the Axiom parser (compiler.py).

Run with:
    pytest tests/test_compiler.py -v
"""

import pytest
import sys
import os

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from src.compiler import (
    AxiomCompiler, AxiomParseError,
    System, Declaration, Assertion, Constraint, Rule,
    ChannelDecl, Send, Recv, Literal, Variable, Binary, Alloc, Free,
)


@pytest.fixture
def parser():
    return AxiomCompiler()


# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------

def parse(parser, src):
    return parser.parse(src)


def first_system(alt) -> System:
    return next(s for s in alt if isinstance(s, System))


# ===========================================================================
# VALID PROGRAMS — parser must succeed and produce correct ALT nodes
# ===========================================================================

class TestValidPrograms:

    def test_global_val_assert_limit(self, parser):
        alt = parse(parser, """
            val x: Int
            assert x = 42
            limit x < 100
        """)
        # Global stmts wrapped in __global__ system
        sys = first_system(alt)
        assert sys.name == "__global__"
        types = [type(s) for s in sys.body]
        assert Declaration in types
        assert Assertion   in types
        assert Constraint  in types

    def test_system_with_rule(self, parser):
        alt = parse(parser, """
            system Counter {
                val n = 0
                rule tick {
                    next(n) = n + 1
                }
                always(n >= 0)
            }
        """)
        sys = first_system(alt)
        assert sys.name == "Counter"
        decls = [s for s in sys.body if isinstance(s, Declaration)]
        rules = [s for s in sys.body if isinstance(s, Rule)]
        assert len(decls) == 1 and decls[0].name == "n"
        assert len(rules) == 1 and rules[0].name == "tick"

    def test_type_inference_int(self, parser):
        alt = parse(parser, "val x = 0")
        sys = first_system(alt)
        decl = next(s for s in sys.body if isinstance(s, Declaration))
        assert decl.type == "Int"
        assert isinstance(decl.initial_value, Literal)
        assert decl.initial_value.value == 0

    def test_type_inference_float(self, parser):
        alt = parse(parser, "val x = 3.14")
        sys = first_system(alt)
        decl = next(s for s in sys.body if isinstance(s, Declaration))
        assert decl.type == "Float"
        assert abs(decl.initial_value.value - 3.14) < 1e-9

    def test_explicit_int_type(self, parser):
        alt = parse(parser, "val count: Int = 10")
        sys = first_system(alt)
        decl = next(s for s in sys.body if isinstance(s, Declaration))
        assert decl.type == "Int"

    def test_explicit_float_type(self, parser):
        alt = parse(parser, "val temp: Float = 98.6")
        sys = first_system(alt)
        decl = next(s for s in sys.body if isinstance(s, Declaration))
        assert decl.type == "Float"

    def test_pointer_type(self, parser):
        alt = parse(parser, """
            system Heap {
                rule alloc {
                    val p: *Float = new(42.0)
                }
            }
        """)
        sys = first_system(alt)
        rule = next(s for s in sys.body if isinstance(s, Rule))
        decl = next(s for s in rule.body if isinstance(s, Declaration))
        assert decl.type == "*Float"
        assert isinstance(decl.initial_value, Alloc)

    def test_always_constraint(self, parser):
        alt = parse(parser, """
            system S {
                val x = 0
                always(x >= 0)
            }
        """)
        sys = first_system(alt)
        constraints = [s for s in sys.body if isinstance(s, Constraint)]
        assert len(constraints) == 1
        assert constraints[0].temporal_op == "always"

    def test_eventually_constraint(self, parser):
        alt = parse(parser, """
            system S {
                val x = 0
                rule step { next(x) = x + 1 }
                eventually(x >= 10)
            }
        """)
        sys = first_system(alt)
        constraints = [s for s in sys.body if isinstance(s, Constraint)]
        assert any(c.temporal_op == "eventually" for c in constraints)

    def test_limit_constraint(self, parser):
        alt = parse(parser, "val v: Float\nlimit v < 1.0")
        sys = first_system(alt)
        constraints = [s for s in sys.body if isinstance(s, Constraint)]
        assert len(constraints) == 1
        assert constraints[0].temporal_op is None  # 'limit' has no temporal op

    def test_channel_declaration(self, parser):
        alt = parse(parser, "channel Pipe : Float")
        channels = [s for s in alt if isinstance(s, ChannelDecl)]
        assert len(channels) == 1
        assert channels[0].name == "Pipe"
        assert channels[0].type == "Float"

    def test_send_recv(self, parser):
        alt = parse(parser, """
            channel C : Float
            system A {
                val x = 1.0
                rule step { send(C, x) }
            }
            system B {
                val y = 0.0
                rule step { recv(C, y) }
            }
        """)
        systems = [s for s in alt if isinstance(s, System)]
        assert len(systems) == 2
        a = next(s for s in systems if s.name == "A")
        b = next(s for s in systems if s.name == "B")
        a_rule = next(s for s in a.body if isinstance(s, Rule))
        b_rule = next(s for s in b.body if isinstance(s, Rule))
        assert any(isinstance(s, Send) for s in a_rule.body)
        assert any(isinstance(s, Recv) for s in b_rule.body)

    def test_next_variable(self, parser):
        alt = parse(parser, """
            system S {
                val x = 0
                rule step { next(x) = x + 1 }
            }
        """)
        sys = first_system(alt)
        rule = next(s for s in sys.body if isinstance(s, Rule))
        assertion = next(s for s in rule.body if isinstance(s, Assertion))
        # next(x) = x + 1  →  Binary(Variable(x, is_next=True), =, Binary(...))
        assert isinstance(assertion.expr, Binary)
        assert assertion.expr.left.is_next is True
        assert assertion.expr.left.name == "x"

    def test_cpp_comment_ignored(self, parser):
        alt = parse(parser, """
            // This is a comment
            val x: Int  // inline comment
            assert x = 5
        """)
        sys = first_system(alt)
        assert len([s for s in sys.body if isinstance(s, Declaration)]) == 1

    def test_binary_operators(self, parser):
        for op in ["+", "-", "*", "/"]:
            alt = parse(parser, f"val x: Float\nassert x = 1.0 {op} 2.0")
            sys = first_system(alt)
            assertion = next(s for s in sys.body if isinstance(s, Assertion))
            assert isinstance(assertion.expr, Binary)
            assert assertion.expr.op == "="
            rhs = assertion.expr.right
            assert isinstance(rhs, Binary)
            assert rhs.op == op

    def test_comparison_operators(self, parser):
        for op in ["<", ">", "<=", ">="]:
            alt = parse(parser, f"val x: Int\nlimit x {op} 10")
            sys = first_system(alt)
            constraint = next(s for s in sys.body if isinstance(s, Constraint))
            assert isinstance(constraint.expr, Binary)
            assert constraint.expr.op == op

    def test_negative_number(self, parser):
        alt = parse(parser, "val x = -5")
        sys = first_system(alt)
        decl = next(s for s in sys.body if isinstance(s, Declaration))
        assert decl.initial_value.value == -5

    def test_multiple_systems(self, parser):
        alt = parse(parser, """
            system A { val x = 0 }
            system B { val y = 1 }
        """)
        systems = [s for s in alt if isinstance(s, System)]
        names = {s.name for s in systems}
        assert "A" in names and "B" in names

    def test_empty_system(self, parser):
        alt = parse(parser, "system Empty {}")
        sys = first_system(alt)
        assert sys.name == "Empty"
        assert sys.body == []

    def test_decl_type_only(self, parser):
        """val x: Int with no initial value."""
        alt = parse(parser, "val x: Int")
        sys = first_system(alt)
        decl = next(s for s in sys.body if isinstance(s, Declaration))
        assert decl.name == "x"
        assert decl.type == "Int"
        assert decl.initial_value is None


# ===========================================================================
# INVALID PROGRAMS — parser must raise AxiomParseError
# ===========================================================================

class TestParseErrors:

    def test_unknown_keyword(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "function foo() {}")

    def test_missing_system_brace_open(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system Broken val x = 0 }")

    def test_missing_system_brace_close(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system Broken { val x = 0")

    def test_missing_rule_brace_close(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { rule step { next(x) = x + 1 }")

    def test_invalid_type(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "val x: String = 0")

    def test_malformed_always(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { always x >= 0 }")  # missing parens

    def test_malformed_eventually(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { eventually x >= 0 }")

    def test_send_missing_args(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { rule r { send(C) } }")

    def test_recv_missing_args(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { rule r { recv(C) } }")

    def test_channel_missing_type(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "channel Pipe")

    def test_channel_missing_colon(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "channel Pipe Float")

    def test_bare_expression_invalid(self, parser):
        """A bare operator with no operands should fail."""
        with pytest.raises(AxiomParseError):
            parse(parser, "val x: Int\nassert + 5")

    def test_next_missing_parens(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { rule r { next x = x + 1 } }")

    def test_new_missing_parens(self, parser):
        with pytest.raises(AxiomParseError):
            parse(parser, "system S { rule r { val p: *Float = new 42.0 } }")

    def test_empty_input(self, parser):
        """Empty source should parse to an empty ALT, not raise."""
        alt = parse(parser, "")
        assert alt == []

    def test_only_comments(self, parser):
        """Source with only comments should parse to empty ALT."""
        alt = parse(parser, "// just a comment\n// another one")
        assert alt == []

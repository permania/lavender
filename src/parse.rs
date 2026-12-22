use std::char;

use chumsky::{
    IterParser, Parser,
    error::Rich,
    extra,
    pratt::{infix, left, prefix},
    primitive::{choice, end, just, none_of},
    recursive::recursive,
    span::Spanned,
    text::{self, ascii, whitespace},
};

use crate::types::{BinOp, Expr, Field, Program, Statement, UnOp};

fn word<'src>() -> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone
{
    ascii::ident()
        .map(|n| match n {
            "true" => Expr::Boolean(true),
            "false" => Expr::Boolean(false),
            _ => Expr::Reference(n.to_string()),
        })
        .spanned()
}

fn number<'src>()
-> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone {
    let prepoint = text::digits(10);
    let postpoint = just(".").then(prepoint);

    prepoint
        .then(postpoint.or_not())
        .to_slice()
        .try_map(|n: &str, m| n.parse::<f64>().map_err(|e| Rich::custom(m, e.to_string())))
        .map(Expr::Number)
        .spanned()
}

fn string<'src>()
-> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone {
    let escape = just('\\').ignore_then(choice((
        just('\\'),
        just('/'),
        just('"'),
        just('n').to('\n'),
        just('r').to('\r'),
        just('t').to('\t'),
    )));

    none_of("\\\"")
        .or(escape)
        .repeated()
        .fold(String::new(), |mut acc, n| {
            acc.push(n);
            acc
        })
        .delimited_by(just('"'), just('"'))
        .map(|s| Expr::String(s))
        .spanned()
}

fn list<'src>(
    expr: impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone,
) -> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone {
    let elts = expr
        .separated_by(just(',').padded())
        .allow_trailing()
        .collect::<Vec<Spanned<Expr>>>()
        .map(Expr::List);

    elts.padded()
        .delimited_by(just('['), just(']'))
        .spanned()
        .padded()
}

fn record<'src>(
    expr: impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone,
) -> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone {
    field(expr)
        .padded()
        .separated_by(just(';').padded())
        .allow_trailing()
        .collect::<Vec<Spanned<Field>>>()
        .delimited_by(just('{'), just('}'))
        .map(|v| Expr::Record(v))
        .spanned()
        .padded()
}

fn field<'src>(
    expr: impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone,
) -> impl Parser<'src, &'src str, Spanned<Field>, extra::Err<Rich<'src, char>>> + Clone {
    let inherited = just('+').ignore_then(ascii::ident().spanned()).map(
        |Spanned { inner: key, span }: Spanned<&'src str>| {
            let value = Spanned::new(Expr::Reference(key.to_owned()), span);
            (key.to_owned(), value)
        },
    );

    let explicit = ascii::ident()
        .then_ignore(just(':').padded())
        .then(expr)
        .map(|(key, value)| (key.to_owned(), value));

    choice((inherited, explicit)).spanned()
}

fn op<'src>(
    atom: impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone,
) -> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone {
    let op = |c| just(c).padded();
    atom.pratt((
        // Logical OR
        infix(left(1), op("||"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        // Logical AND
        infix(left(2), op("&&"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        // Equality
        infix(left(3), op("=="), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Eq,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(3), op("!="), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::NotEq,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        // Ordering
        infix(left(4), op("<"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Less,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(4), op(">"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Greater,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(4), op("<="), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::LessEq,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(4), op(">="), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::GreaterEq,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        // Membership
        infix(left(5), op("@"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Member,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        // Addition and subtraction
        infix(left(6), op("+"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Add,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(6), op("-"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Sub,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        // Multiplication, division, modulo
        infix(left(7), op("*"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Mul,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(7), op("/"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Div,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(7), op("%"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Mod,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        prefix(8, op("-"), |_, rhs, e| Spanned {
            inner: Expr::Unary {
                op: UnOp::Negate,
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        prefix(8, op("!"), |_, rhs, e| Spanned {
            inner: Expr::Unary {
                op: UnOp::Not,
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
        infix(left(9), op("::"), |lhs, _, rhs, e| Spanned {
            inner: Expr::Binary {
                op: BinOp::Access,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            },
            span: e.span(),
        }),
    ))
}

fn expr<'src>() -> impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone
{
    recursive(|expr| {
        let parens = expr
            .clone()
            .delimited_by(just('(').padded(), just(')').padded());
        let atom = choice((
            number(),
            string(),
            word(),
            list(expr.clone()),
            record(expr.clone()),
            parens,
        ));

        op(atom)
    })
}

fn program<'src>(
    expr: impl Parser<'src, &'src str, Spanned<Expr>, extra::Err<Rich<'src, char>>> + Clone,
) -> impl Parser<'src, &'src str, Spanned<Program>, extra::Err<Rich<'src, char>>> + Clone {
    let binding = ascii::ident()
        .then_ignore(just('=').padded())
        .then(expr.clone())
        .map(|(i, e)| Statement::Bind {
            name: i.to_owned(),
            value: e,
        })
        .spanned();

    let export = just("->")
        .padded()
        .ignore_then(expr)
        .map(Statement::Export)
        .spanned();

    binding
        .separated_by(just(',').padded())
        .allow_trailing()
        .collect::<Vec<_>>()
        .then_ignore(whitespace())
        .then(export)
        .map(|(mut bindings, export)| {
            bindings.push(export);
            bindings
        })
        .spanned()
        .padded()
        .then_ignore(end())
}

fn main() {
    let cases = [
        // Basic programs
        "",
        "-> 1",
        "-> 5",
        "-> true",
        "-> false",
        "-> null",
        "-> \"hello\"",
        "x = 5, -> x",
        "x = 5, y = 10, -> x + y",
        // Whitespace and statement boundaries
        "-> 1 ",
        "-> 1  ",
        "\t-> 1\t",
        "\n-> 1\n",
        " -> 1",
        "  -> 1  ",
        "x = 1 -> x",
        "x = 1, -> x",
        "x = 1 , -> x",
        "x = 1,->x",
        "x=1,->x",
        "x = 1,\ny = 2,\n-> x",
        "x = 1,\n    y = 2,\n    -> x",
        "x = 1, y = 2 -> x",
        "x = 1, y = 2, -> x",
        "x = 1, y = 2, z = 3, -> z",
        // Bindings
        "x = 1, -> x",
        "x = 1, y = 2, -> x",
        "x = 1, y = 2, -> y",
        "x = 1, y = 2, -> x + y",
        "foo = \"bar\", -> foo",
        "foo = true, -> foo",
        "foo = [1, 2, 3], -> foo",
        "foo = { bar: 1 }, -> foo",
        "x = 1 + 2, -> x",
        "x = (1 + 2), -> x",
        // Exports
        "-> 1",
        "-> \"hello\"",
        "-> true",
        "-> [1, 2, 3]",
        "-> { foo: 1 }",
        "x = 1, -> x",
        "x = 1, -> x + 1",
        "x = 1, -> { value: x }",
        // Inherited record fields
        "kipc = \"/path/to/kipc\", margin = 4, -> { +kipc; +margin }",
        "kipc = \"/path/to/kipc\", -> { +kipc }",
        "margin = 4, -> { +margin; other: 2 }",
        "x = 1, -> { +x; y: 2 }",
        "-> { +foo }",
        "-> { +foo; +bar }",
        "-> { foo: 1; +bar }",
        "-> { +foo; bar: 1 }",
        // Nested structures
        "-> []",
        "-> [1]",
        "-> [1, 2, 3]",
        "-> {}",
        "-> { foo: 1 }",
        "-> { foo: 1; bar: 2 }",
        "-> { foo: [1, 2, 3] }",
        "-> { foo: { bar: 1 } }",
        "-> [{ foo: 1 }, { bar: 2 }]",
        "x = { foo: 1; bar: 2 }, -> x::foo",
        "x = [1, 2, 3], -> x",
        // Expressions and operators
        "-> 1 + 2",
        "-> 1 - 2",
        "-> 2 * 3",
        "-> 6 / 2",
        "-> 7 % 3",
        "-> -1",
        "-> !true",
        "-> 1 == 1",
        "-> 1 != 2",
        "-> 1 < 2",
        "-> 2 > 1",
        "-> 1 <= 2",
        "-> 2 >= 1",
        "-> true && false",
        "-> true || false",
        "-> 1 @ [1, 2, 3]",
        "-> foo::bar",
        "-> foo::bar::baz",
        "-> (1 + 2) * 3",
        "-> 1 + 2 * 3",
        "-> (1 < 2) < 3",
        // Number parser cases
        "-> 1.095",
        "-> +",
        "-> -",
        "-> 1.",
        "-> 01",
        "-> 5",
        "-> 53",
        "-> 1",
        "-> -1",
        "-> t",
        "-> 5.3",
        "-> -1.2",
        "-> 1.r",
        "-> inf",
        "-> nan",
        // Malformed programs
        ", -> 1",
        ",, -> 1",
        "x = 1,, -> x",
        "x = 1, , -> x",
        "x = 1, y = 2,, -> x",
        "x = 1",
        "x = 1,",
        "x = 1, y = 2",
        "->",
        "x = 1, ->",
        "-> 1, -> 2",
        "-> 1 garbage",
        "x = 1, -> x garbage",
        "x = 1, y = 2, -> x garbage",
        "= 1, -> 1",
        "x =, -> x",
        "x = 1, y =, -> x",
        "x = 1 ->",
        "x = 1, y = 2 ->",
        "x = 1, y = 2, z = -> x",
        "x = 1, -> x,",
        "x = 1, -> x, -> y",
        "x = 1, y = 2, -> x, z = 3",
        // Malformed expressions
        "-> 1 +",
        "-> 1 *",
        "-> 1 == ",
        "-> (1 + 2",
        "-> 1 + 2)",
        "-> ()",
        "-> 1 <",
        "-> !",
        "-> --1",
        "-> 1 + + 2",
        // Malformed records and lists
        "-> {",
        "-> { foo: }",
        "-> { foo }",
        "-> { foo: 1",
        "-> { foo: 1; }",
        "-> { ; foo: 1 }",
        "-> [",
        "-> [1,",
        "-> [1,, 2]",
        "-> { foo: 1; bar: }",
        // Semantic edge cases (syntactically valid)
        "x = 1, x = 2, -> x",
        "x = 1, y = x, -> y",
        "x = y, -> x",
        "-> unknown",
        "-> foo::bar",
        "x = x, -> x",
        "x = 1, y = 2, -> x::y",
    ];

    for c in cases {
        println!("{:?}", program(expr()).parse(c));
    }
}

#[cfg(test)]
mod tests {
    use chumsky::span::Spanned;

    use super::*;

    // -------------------------------------------------------------------------
    // Helpers
    // -------------------------------------------------------------------------

    fn parse_expr(src: &str) -> Spanned<Expr> {
        expr()
            .parse(src)
            .into_result()
            .expect("expression should parse")
    }

    fn parse_program(src: &str) -> Spanned<Vec<Spanned<Statement>>> {
        program(expr())
            .parse(src)
            .into_result()
            .expect("program should parse")
    }

    fn spanned(inner: Expr) -> Spanned<Expr> {
        Spanned {
            inner,
            span: (0..0).into(),
        }
    }

    // Recursively remove source locations so structural tests don't depend
    // on span values. Dedicated span tests below check those separately.
    fn normalize(expr: Expr) -> Expr {
        match expr {
            Expr::List(items) => Expr::List(
                items
                    .into_iter()
                    .map(|item| spanned(normalize(item.inner)))
                    .collect(),
            ),

            Expr::Record(fields) => Expr::Record(
                fields
                    .into_iter()
                    .map(|field| {
                        let (name, value) = field.inner;

                        Spanned {
                            inner: (name, spanned(normalize(value.inner))),
                            span: (0..0).into(),
                        }
                    })
                    .collect(),
            ),

            Expr::Binary { op, lhs, rhs } => Expr::Binary {
                op,
                lhs: Box::new(spanned(normalize(lhs.inner))),
                rhs: Box::new(spanned(normalize(rhs.inner))),
            },

            Expr::Unary { op, rhs } => Expr::Unary {
                op,
                rhs: Box::new(spanned(normalize(rhs.inner))),
            },

            other => other,
        }
    }

    fn assert_expr(src: &str, expected: Expr) {
        let parsed = parse_expr(src);

        assert_eq!(normalize(parsed.inner), expected, "source: {src}");
    }

    fn assert_expr_fails(src: &str) {
        assert!(
            expr().parse(src).into_result().is_err(),
            "expression should fail: {src}"
        );
    }

    fn assert_program_ok(src: &str, expected_len: usize) {
        let parsed = parse_program(src);
        assert_eq!(parsed.inner.len(), expected_len, "source: {src}");
    }

    fn assert_program_fails(src: &str) {
        assert!(
            program(expr()).parse(src).into_result().is_err(),
            "program should fail: {src}"
        );
    }

    fn num(n: f64) -> Expr {
        Expr::Number(n)
    }

    fn string(s: &str) -> Expr {
        Expr::String(s.to_owned())
    }

    fn boolean(b: bool) -> Expr {
        Expr::Boolean(b)
    }

    fn reference(name: &str) -> Expr {
        Expr::Reference(name.to_owned())
    }

    fn list(items: Vec<Expr>) -> Expr {
        Expr::List(items.into_iter().map(spanned).collect())
    }

    fn record(fields: Vec<(&str, Expr)>) -> Expr {
        Expr::Record(
            fields
                .into_iter()
                .map(|(name, value)| Spanned {
                    inner: (name.to_owned(), spanned(value)),
                    span: (0..0).into(),
                })
                .collect(),
        )
    }

    fn binary(op: BinOp, lhs: Expr, rhs: Expr) -> Expr {
        Expr::Binary {
            op,
            lhs: Box::new(spanned(lhs)),
            rhs: Box::new(spanned(rhs)),
        }
    }

    fn unary(op: UnOp, rhs: Expr) -> Expr {
        Expr::Unary {
            op,
            rhs: Box::new(spanned(rhs)),
        }
    }

    // -------------------------------------------------------------------------
    // Numbers
    // -------------------------------------------------------------------------

    #[test]
    fn parses_integer() {
        assert_expr("5", num(5.0));
    }

    #[test]
    fn parses_float() {
        assert_expr("1.5", num(1.5));
    }

    #[test]
    fn parses_leading_zeroes() {
        assert_expr("01", num(1.0));
    }

    #[test]
    fn parses_negative_number() {
        assert_expr("-5", unary(UnOp::Negate, num(5.0)));
    }

    #[test]
    fn parses_negative_float() {
        assert_expr("-1.5", unary(UnOp::Negate, num(1.5)));
    }

    // -------------------------------------------------------------------------
    // Strings
    // -------------------------------------------------------------------------

    #[test]
    fn parses_string() {
        assert_expr(
            r#""hello 1234 this is my string""#,
            string("hello 1234 this is my string"),
        );
    }

    #[test]
    fn parses_escaped_string() {
        assert_expr(r#""hello \\ world""#, string(r"hello \ world"));
    }

    #[test]
    fn parses_empty_string() {
        assert_expr(r#""""#, string(""));
    }

    #[test]
    fn rejects_unterminated_string() {
        assert_expr_fails(r#""hello world"#);
    }

    #[test]
    fn rejects_trailing_escape_in_string() {
        assert_expr_fails(r#" "abc\" "#);
    }

    // -------------------------------------------------------------------------
    // Booleans and references
    // -------------------------------------------------------------------------

    #[test]
    fn parses_true() {
        assert_expr("true", boolean(true));
    }

    #[test]
    fn parses_false() {
        assert_expr("false", boolean(false));
    }

    #[test]
    fn parses_boolean_prefix_as_reference() {
        assert_expr("trueFALSE", reference("trueFALSE"));
    }

    #[test]
    fn parses_reference() {
        assert_expr("a", reference("a"));
    }

    #[test]
    fn parses_inf_as_reference() {
        assert_expr("inf", reference("inf"));
    }

    #[test]
    fn parses_nan_as_reference() {
        assert_expr("nan", reference("nan"));
    }

    #[test]
    fn parses_null_as_reference() {
        assert_expr("null", reference("null"));
    }

    // -------------------------------------------------------------------------
    // Lists
    // -------------------------------------------------------------------------

    #[test]
    fn parses_empty_list() {
        assert_expr("[]", list(vec![]));
    }

    #[test]
    fn parses_list_with_single_element() {
        assert_expr(r#"["a string"]"#, list(vec![string("a string")]));
    }

    #[test]
    fn parses_list_with_multiple_elements() {
        assert_expr(
            r#"["a string", 123, idents, "another string"]"#,
            list(vec![
                string("a string"),
                num(123.0),
                reference("idents"),
                string("another string"),
            ]),
        );
    }

    #[test]
    fn parses_list_with_whitespace() {
        assert_expr(
            r#"[ "a string", 123, idents, "another string" ]"#,
            list(vec![
                string("a string"),
                num(123.0),
                reference("idents"),
                string("another string"),
            ]),
        );
    }

    #[test]
    fn parses_nested_lists() {
        assert_expr(
            "[[1, 2], [3, 4]]",
            list(vec![
                list(vec![num(1.0), num(2.0)]),
                list(vec![num(3.0), num(4.0)]),
            ]),
        );
    }

    #[test]
    fn parses_mixed_nested_list() {
        assert_expr(
            r#"[1, "hello", [true, false], { key: value; }]"#,
            list(vec![
                num(1.0),
                string("hello"),
                list(vec![boolean(true), boolean(false)]),
                record(vec![("key", reference("value"))]),
            ]),
        );
    }

    #[test]
    fn rejects_list_with_invalid_element() {
        assert_expr_fails(r#"["a string", 123, 5idents, "another string"]"#);
    }

    // -------------------------------------------------------------------------
    // Records
    // -------------------------------------------------------------------------

    #[test]
    fn parses_empty_record() {
        assert_expr("{}", record(vec![]));
    }

    #[test]
    fn parses_record() {
        assert_expr("{ key: value }", record(vec![("key", reference("value"))]));
    }

    #[test]
    fn parses_record_with_trailing_semicolon() {
        assert_expr("{ key: value; }", record(vec![("key", reference("value"))]));
    }

    #[test]
    fn parses_record_with_whitespace() {
        assert_expr("{ key : value }", record(vec![("key", reference("value"))]));
    }

    #[test]
    fn parses_record_with_multiple_fields() {
        assert_expr(
            "{ key: value; key2: value2 }",
            record(vec![
                ("key", reference("value")),
                ("key2", reference("value2")),
            ]),
        );
    }

    #[test]
    fn parses_record_with_multiple_fields_and_whitespace() {
        assert_expr(
            "{ key : value ; key2 : value2 }",
            record(vec![
                ("key", reference("value")),
                ("key2", reference("value2")),
            ]),
        );
    }

    #[test]
    fn parses_record_with_expression_value() {
        assert_expr(
            "{ key: value + other }",
            record(vec![(
                "key",
                binary(BinOp::Add, reference("value"), reference("other")),
            )]),
        );
    }

    #[test]
    fn parses_record_inheritance() {
        assert_expr("{ +key }", record(vec![("key", reference("key"))]));
    }

    #[test]
    fn parses_record_inheritance_without_trailing_semicolon() {
        assert_expr(
            "{ +a; +b }",
            record(vec![("a", reference("a")), ("b", reference("b"))]),
        );
    }

    #[test]
    fn parses_record_inheritance_with_inf_prefix() {
        assert_expr(
            "{ +inf_thing; }",
            record(vec![("inf_thing", reference("inf_thing"))]),
        );
    }

    #[test]
    fn parses_record_inheritance_with_nan_prefix() {
        assert_expr(
            "{ +nan_thing; }",
            record(vec![("nan_thing", reference("nan_thing"))]),
        );
    }

    #[test]
    fn parses_mixed_record() {
        assert_expr(
            "{ +key; key2: value2 }",
            record(vec![
                ("key", reference("key")),
                ("key2", reference("value2")),
            ]),
        );
    }

    #[test]
    fn parses_nested_record() {
        assert_expr(
            r#"{ package: { name: "test"; }; }"#,
            record(vec![("package", record(vec![("name", string("test"))]))]),
        );
    }

    #[test]
    fn parses_nested_record_with_list_field() {
        assert_expr(
            r#"
                {
                    a: {
                        b: "c";
                        d: ["e"];
                    };
                }
            "#,
            record(vec![(
                "a",
                record(vec![("b", string("c")), ("d", list(vec![string("e")]))]),
            )]),
        );
    }

    #[test]
    fn parses_two_nested_records() {
        assert_expr(
            r#"
                {
                    a: {
                        x: 1;
                    };

                    b: {
                        y: 2;
                    };
                }
            "#,
            record(vec![
                ("a", record(vec![("x", num(1.0))])),
                ("b", record(vec![("y", num(2.0))])),
            ]),
        );
    }

    #[test]
    fn parses_record_with_list_field() {
        assert_expr(
            r#"{ authors: ["user1"]; }"#,
            record(vec![("authors", list(vec![string("user1")]))]),
        );
    }

    #[test]
    fn rejects_inherited_number() {
        assert_expr_fails("{ +5 }");
    }

    #[test]
    fn rejects_empty_inheritance() {
        assert_expr_fails("{ + ; key: value }");
    }

    #[test]
    fn rejects_whitespace_between_inheritance_operator_and_identifier() {
        assert_expr_fails("{ + var }");
    }

    #[test]
    fn rejects_record_with_missing_colon() {
        assert_expr_fails("{ key value }");
    }

    // -------------------------------------------------------------------------
    // Unary operators
    // -------------------------------------------------------------------------

    #[test]
    fn parses_negation() {
        assert_expr("-1", unary(UnOp::Negate, num(1.0)));
    }

    #[test]
    fn parses_logical_not() {
        assert_expr("!true", unary(UnOp::Not, boolean(true)));
    }

    #[test]
    fn parses_nested_unary_operators() {
        assert_expr("--1", unary(UnOp::Negate, unary(UnOp::Negate, num(1.0))));
    }

    #[test]
    fn parses_mixed_nested_unary_operators() {
        assert_expr("!-1", unary(UnOp::Not, unary(UnOp::Negate, num(1.0))));
    }

    // -------------------------------------------------------------------------
    // Binary operators
    // -------------------------------------------------------------------------

    #[test]
    fn parses_binary_operators() {
        let cases = [
            ("1 + 2", BinOp::Add),
            ("1 - 2", BinOp::Sub),
            ("1 * 2", BinOp::Mul),
            ("1 / 2", BinOp::Div),
            ("1 % 2", BinOp::Mod),
            ("1 < 2", BinOp::Less),
            ("1 == 2", BinOp::Eq),
            ("1 != 2", BinOp::NotEq),
            ("1 > 2", BinOp::Greater),
            ("1 <= 2", BinOp::LessEq),
            ("1 >= 2", BinOp::GreaterEq),
            ("true && false", BinOp::And),
            ("true || false", BinOp::Or),
            ("1 @ 2", BinOp::Member),
            ("a :: b", BinOp::Access),
        ];

        for (src, op) in cases {
            assert_expr(
                src,
                binary(
                    op,
                    match op {
                        BinOp::And | BinOp::Or => boolean(true),
                        BinOp::Access => reference("a"),
                        _ => num(1.0),
                    },
                    match op {
                        BinOp::And | BinOp::Or => boolean(false),
                        BinOp::Access => reference("b"),
                        _ => num(2.0),
                    },
                ),
            );
        }
    }

    #[test]
    fn parses_string_binary_operator() {
        assert_expr(
            r#""hello" + " world""#,
            binary(BinOp::Add, string("hello"), string(" world")),
        );
    }

    // -------------------------------------------------------------------------
    // Operator precedence and associativity
    // -------------------------------------------------------------------------

    #[test]
    fn parses_multiplication_before_addition() {
        assert_expr(
            "2 * 3 + 4",
            binary(BinOp::Add, binary(BinOp::Mul, num(2.0), num(3.0)), num(4.0)),
        );
    }

    #[test]
    fn parses_addition_before_multiplication() {
        assert_expr(
            "2 + 3 * 4",
            binary(BinOp::Add, num(2.0), binary(BinOp::Mul, num(3.0), num(4.0))),
        );
    }

    #[test]
    fn parses_left_associative_addition() {
        assert_expr(
            "2 + 3 + 4",
            binary(BinOp::Add, binary(BinOp::Add, num(2.0), num(3.0)), num(4.0)),
        );
    }

    #[test]
    fn parses_left_associative_subtraction() {
        assert_expr(
            "10 - 3 - 2",
            binary(
                BinOp::Sub,
                binary(BinOp::Sub, num(10.0), num(3.0)),
                num(2.0),
            ),
        );
    }

    #[test]
    fn parses_parenthesized_expression() {
        assert_expr(
            "(2 + 3) * 4",
            binary(BinOp::Mul, binary(BinOp::Add, num(2.0), num(3.0)), num(4.0)),
        );
    }

    #[test]
    fn parses_logical_precedence() {
        assert_expr(
            "true || false && true",
            binary(
                BinOp::Or,
                boolean(true),
                binary(BinOp::And, boolean(false), boolean(true)),
            ),
        );
    }

    #[test]
    fn parses_comparison_precedence() {
        assert_expr(
            "1 + 2 < 3 * 4",
            binary(
                BinOp::Less,
                binary(BinOp::Add, num(1.0), num(2.0)),
                binary(BinOp::Mul, num(3.0), num(4.0)),
            ),
        );
    }

    #[test]
    fn parses_chained_comparison() {
        assert_expr(
            "1 < 2 < 3",
            binary(
                BinOp::Less,
                binary(BinOp::Less, num(1.0), num(2.0)),
                num(3.0),
            ),
        );
    }

    #[test]
    fn unary_binds_tighter_than_member() {
        assert_expr(
            "-a @ b",
            binary(
                BinOp::Member,
                unary(UnOp::Negate, reference("a")),
                reference("b"),
            ),
        );
    }

    #[test]
    fn access_binds_tighter_than_unary() {
        assert_expr(
            "-a :: b",
            unary(
                UnOp::Negate,
                binary(BinOp::Access, reference("a"), reference("b")),
            ),
        );
    }

    // -------------------------------------------------------------------------
    // Bindings and exports
    // -------------------------------------------------------------------------

    #[test]
    fn parses_binding() {
        let parsed = parse_program("a = 5, -> a");

        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Bind { name, value }
                if name == "a"
                    && normalize(value.inner.clone()) == num(5.0)
        ));
    }

    #[test]
    fn parses_binding_with_reference_value() {
        let parsed = parse_program("b = a, -> b");

        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Bind { name, value }
                if name == "b"
                    && normalize(value.inner.clone()) == reference("a")
        ));
    }

    #[test]
    fn parses_export() {
        let parsed = parse_program("-> 5");

        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Export(value)
                if normalize(value.inner.clone()) == num(5.0)
        ));
    }

    #[test]
    fn parses_export_of_reference() {
        let parsed = parse_program("-> colors");

        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Export(value)
                if normalize(value.inner.clone()) == reference("colors")
        ));
    }

    #[test]
    fn parses_export_without_whitespace() {
        let parsed = parse_program("->5");

        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Export(value)
                if normalize(value.inner.clone()) == num(5.0)
        ));
    }

    #[test]
    fn parses_program_with_multiple_bindings() {
        let parsed = parse_program(
            r#"
                kipc = "/path/to/kipc",
                margin = 4,
                -> margin
            "#,
        );

        assert_eq!(parsed.inner.len(), 3);
        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Bind { name, value }
                if name == "kipc"
                    && normalize(value.inner.clone()) == string("/path/to/kipc")
        ));
        assert!(matches!(
            &parsed.inner[1].inner,
            Statement::Bind { name, value }
                if name == "margin"
                    && normalize(value.inner.clone()) == num(4.0)
        ));
        assert!(matches!(
            &parsed.inner[2].inner,
            Statement::Export(value)
                if normalize(value.inner.clone()) == reference("margin")
        ));
    }

    #[test]
    fn rejects_program_with_trailing_comma() {
        assert_program_fails(
            r#"
                a = 1,
                b = 2,
                -> a + b,
            "#,
        );
    }

    #[test]
    fn parses_non_flat_program() {
        let parsed = parse_program(
            r#"
                string_flag = "hello world",
                border_weight = 15,
                boolean_flag = false,

                config = {
                    +string_flag;
                    +border_weight;
                    +boolean_flag;
                },

                -> config
            "#,
        );

        assert_eq!(parsed.inner.len(), 5);

        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Bind { name, value }
                if name == "string_flag"
                    && normalize(value.inner.clone()) == string("hello world")
        ));

        assert!(matches!(
            &parsed.inner[1].inner,
            Statement::Bind { name, value }
                if name == "border_weight"
                    && normalize(value.inner.clone()) == num(15.0)
        ));

        assert!(matches!(
            &parsed.inner[2].inner,
            Statement::Bind { name, value }
                if name == "boolean_flag"
                    && normalize(value.inner.clone()) == boolean(false)
        ));

        assert!(matches!(
            &parsed.inner[3].inner,
            Statement::Bind { name, value }
                if name == "config"
                    && normalize(value.inner.clone()) == record(vec![
                        ("string_flag", reference("string_flag")),
                        ("border_weight", reference("border_weight")),
                        ("boolean_flag", reference("boolean_flag")),
                    ])
        ));

        assert!(matches!(
            &parsed.inner[4].inner,
            Statement::Export(value)
                if normalize(value.inner.clone()) == reference("config")
        ));
    }

    #[test]
    fn parses_program_with_no_bindings() {
        let parsed = parse_program("-> 5");

        assert_eq!(parsed.inner.len(), 1);
        assert!(matches!(
            &parsed.inner[0].inner,
            Statement::Export(value)
                if normalize(value.inner.clone()) == num(5.0)
        ));
    }

    // -------------------------------------------------------------------------
    // Invalid syntax
    // -------------------------------------------------------------------------

    #[test]
    fn rejects_missing_operand() {
        assert_expr_fails("1 +");
    }

    #[test]
    fn rejects_trailing_tokens_in_expr() {
        assert_expr_fails("1 2");
    }

    #[test]
    fn rejects_missing_closing_parenthesis() {
        assert_expr_fails("(1 + 2");
    }

    #[test]
    fn rejects_missing_closing_list_bracket() {
        assert_expr_fails("[1, 2");
    }

    #[test]
    fn rejects_missing_closing_record_brace() {
        assert_expr_fails("{ key: value");
    }

    #[test]
    fn rejects_invalid_operator() {
        assert_expr_fails("1 ** 2");
    }

    #[test]
    fn rejects_invalid_list_element() {
        assert_expr_fails("[1, 5ident]");
    }

    #[test]
    fn rejects_binding_without_equals() {
        assert_program_fails("a 5, -> a");
    }

    #[test]
    fn rejects_program_without_export() {
        assert_program_fails("a = 5");
    }

    #[test]
    fn rejects_program_with_multiple_exports() {
        assert_program_fails("-> 1, -> 2");
    }

    #[test]
    fn rejects_program_with_invalid_record_inheritance() {
        assert_program_fails("a = 1, -> { +a; + b; }");
    }

    #[test]
    fn rejects_program_with_garbage() {
        assert_program_fails("!!! not valid");
    }

    // -------------------------------------------------------------------------
    // Spans
    // -------------------------------------------------------------------------

    #[test]
    fn expression_span_covers_input() {
        let src = "123";
        let parsed = parse_expr(src);

        assert_eq!(parsed.span, (0..src.len()).into());
    }

    #[test]
    fn nested_expression_has_its_own_span() {
        let src = "1 + 2";
        let parsed = parse_expr(src);

        assert_eq!(parsed.span, (0..src.len()).into());

        if let Expr::Binary { lhs, rhs, .. } = parsed.inner {
            assert_eq!(lhs.span, (0..1).into());
            assert_eq!(rhs.span, (4..5).into());
        } else {
            panic!("expected binary expression");
        }
    }
}

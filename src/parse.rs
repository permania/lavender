use nom::{
    IResult, Parser,
    branch::alt,
    bytes::complete::{escaped_transform, tag},
    character::complete::{alpha1, alphanumeric1, char, multispace0, none_of},
    combinator::{all_consuming, map, opt, peek, recognize, value},
    multi::{many0, separated_list0},
    number::complete::double,
    sequence::{delimited, pair, preceded, separated_pair, terminated},
};

use crate::types::{BinOp, Expr, Program, Span, Statement};

fn ws<'a, F, O>(inner: F) -> impl Parser<Span<'a>, Output = O, Error = nom::error::Error<Span<'a>>>
where
    F: Parser<Span<'a>, Output = O, Error = nom::error::Error<Span<'a>>>,
{
    delimited(multispace0, inner, multispace0)
}

fn identifier(input: Span) -> IResult<Span, Span> {
    recognize((
        alt((alpha1, tag("_"))),
        many0(alt((alphanumeric1, tag("_")))),
    ))
    .parse(input)
}

pub(crate) fn parse_number(input: Span) -> IResult<Span, Expr> {
    map(double, Expr::Number).parse(input)
}

pub(crate) fn parse_string(input: Span) -> IResult<Span, Expr> {
    map(
        delimited(char('"'), parse_string_inner, char('"')),
        Expr::String,
    )
    .parse(input)
}

fn parse_string_inner(input: Span) -> IResult<Span, String> {
    alt((
        map(peek(char('"')), |_| String::new()),
        escaped_transform(
            none_of("\"\\"),
            '\\',
            alt((value('"', char('"')), value('\\', char('\\')))),
        ),
    ))
    .parse(input)
}

pub(crate) fn parse_word(input: Span) -> IResult<Span, Expr> {
    map(identifier, |s: Span| match *s.fragment() {
        "true" => Expr::Bool(true),
        "false" => Expr::Bool(false),
        _ => Expr::Reference(s.to_string()),
    })
    .parse(input)
}

pub(crate) fn parse_list(input: Span) -> IResult<Span, Expr> {
    delimited(char('['), ws(parse_elements), char(']')).parse(input)
}

fn parse_elements(input: Span) -> IResult<Span, Expr> {
    map(separated_list0(ws(char(',')), parse_expr), Expr::List).parse(input)
}

pub(crate) fn parse_record(input: Span) -> IResult<Span, Expr> {
    map(
        delimited(
            ws(char('{')),
            terminated(
                separated_list0(ws(char(';')), parse_field),
                opt(ws(char(';'))),
            ),
            ws(char('}')),
        ),
        Expr::Record,
    )
    .parse(input)
}

fn parse_field(input: Span) -> IResult<Span, (String, Expr)> {
    alt((
        map(preceded(char('+'), identifier), |n: Span| {
            (n.to_string(), Expr::Reference(n.to_string()))
        }),
        map(
            separated_pair(identifier, ws(char(':')), parse_expr),
            |(k, v)| (k.to_string(), v),
        ),
    ))
    .parse(input)
}

fn parse_atom(input: Span) -> IResult<Span, Expr> {
    alt((
        parse_word,
        parse_number,
        parse_string,
        parse_list,
        parse_record,
    ))
    .parse(input)
}

fn parse_expr(input: Span) -> IResult<Span, Expr> {
    alt((
        parse_add,
        parse_number,
        parse_string,
        parse_word,
        parse_list,
        parse_record,
    ))
    .parse(input)
}

fn parse_add(input: Span) -> IResult<Span, Expr> {
    map(
        pair(parse_mult, many0(pair(ws(parse_add_op), parse_mult))),
        |(first, rest)| {
            rest.into_iter()
                .fold(first, |acc, (op, next)| Expr::BinaryOp {
                    op,
                    left: Box::new(acc),
                    right: Box::new(next),
                })
        },
    )
    .parse(input)
}

fn parse_mult(input: Span) -> IResult<Span, Expr> {
    map(
        pair(parse_atom, many0(pair(ws(parse_mul_op), parse_atom))),
        |(first, rest)| {
            rest.into_iter()
                .fold(first, |acc, (op, next)| Expr::BinaryOp {
                    op,
                    left: Box::new(acc),
                    right: Box::new(next),
                })
        },
    )
    .parse(input)
}

fn parse_add_op(input: Span) -> IResult<Span, BinOp> {
    alt((
        map(char('+'), |_| BinOp::Add),
        map(char('-'), |_| BinOp::Sub),
    ))
    .parse(input)
}

fn parse_mul_op(input: Span) -> IResult<Span, BinOp> {
    alt((
        map(char('*'), |_| BinOp::Mul),
        map(char('/'), |_| BinOp::Div),
    ))
    .parse(input)
}

pub(crate) fn parse_binding(input: Span) -> IResult<Span, Statement> {
    map(
        separated_pair(identifier, ws(char('=')), parse_expr),
        |(k, v)| Statement::Bind {
            name: k.to_string(),
            value: v,
        },
    )
    .parse(input)
}

pub(crate) fn parse_export(input: Span) -> IResult<Span, Statement> {
    map(preceded(ws(tag("->")), parse_expr), Statement::Export).parse(input)
}

pub(crate) fn parse_statement(input: Span) -> IResult<Span, Statement> {
    alt((parse_binding, parse_export)).parse(input)
}

pub(crate) fn parse_program(input: &str) -> IResult<Span, Program> {
    let spn = Span::new(input);
    all_consuming(many0(ws(terminated(parse_statement, ws(char(',')))))).parse(spn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sp(s: &str) -> Span {
        Span::new(s)
    }

    #[test]
    fn parses_number() {
        let (rest, expr) = parse_number(sp("5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Number(n) if n == 5.0));
    }

    #[test]
    fn parses_float() {
        let (rest, expr) = parse_number(sp("1.5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Number(n) if n == 1.5));
    }

    #[test]
    fn parses_inf_start() {
        let (rest, expr) = parse_expr(sp("info_player_spawn")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Reference(s) if s == "info_player_spawn"));
    }

    #[test]
    fn parses_nan_reference() {
        let (rest, expr) = parse_expr(sp("nan")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Reference(s) if s == "nan"));
    }

    #[test]
    fn parses_negative_number() {
        let (rest, expr) = parse_number(sp("-5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Number(n) if n == -5.0));
    }

    #[test]
    fn parses_negative_float() {
        let (rest, expr) = parse_number(sp("-1.5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Number(n) if n == -1.5));
    }

    #[test]
    fn parses_boolean() {
        let (rest, expr) = parse_word(sp("true")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Bool(true)));
    }

    #[test]
    fn parses_ident_on_boolean_prefix() {
        let (rest, expr) = parse_word(sp("trueFALSE")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Reference(s) if s == "trueFALSE"));
    }

    #[test]
    fn parses_string() {
        let (rest, expr) = parse_string(sp(r#""hello 1234 this is my string""#)).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::String(s) if s == "hello 1234 this is my string"));
    }

    #[test]
    fn parses_escaped_string() {
        let (rest, expr) = parse_string(sp(r#""hello \\ world""#)).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::String(s) if s == "hello \\ world"));
    }

    #[test]
    fn parses_empty_string() {
        let (rest, expr) = parse_string(sp(r#""""#)).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::String(s) if s == ""));
    }

    #[test]
    fn parses_reference() {
        let (rest, expr) = parse_word(sp("a")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Reference(r) if r == "a"));
    }

    #[test]
    fn parses_reference_with_trailing() {
        let (rest, expr) = parse_word(sp("a trailing")).unwrap();
        assert_eq!(*rest.fragment(), " trailing");
        assert!(matches!(expr, Expr::Reference(r) if r == "a"));
    }

    #[test]
    fn fails_on_reference_with_digit_start() {
        assert!(parse_word(sp("5a")).is_err());
    }

    #[test]
    fn parses_list_with_single_element() {
        let (rest, expr) = parse_list(sp(r#"["a string"]"#)).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::List(v) if v == vec![
                Expr::String("a string".to_string()),
            ]
        ));
    }

    #[test]
    fn parses_list_with_multiple_elements() {
        let (rest, expr) =
            parse_list(sp(r#"["a string", 123, idents, "another string"]"#)).unwrap();

        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::List(v) if v == vec![
                Expr::String("a string".to_string()),
                Expr::Number(123.0),
                Expr::Reference("idents".to_string()),
                Expr::String("another string".to_string()),
            ]
        ));
    }

    #[test]
    fn parses_list_with_whitespace() {
        let (rest, expr) =
            parse_list(sp(r#"[ "a string", 123, idents, "another string" ]"#)).unwrap();

        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::List(v) if v == vec![
                Expr::String("a string".to_string()),
                Expr::Number(123.0),
                Expr::Reference("idents".to_string()),
                Expr::String("another string".to_string()),
            ]
        ));
    }

    #[test]
    fn fails_on_list_with_bad_element() {
        assert!(parse_list(sp(r#"["a string", 123, 5idents, "another string"]"#)).is_err());
    }

    #[test]
    fn parses_record() {
        let (rest, expr) = parse_record(sp("{ key: value }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                String::from("key"),
                Expr::Reference(String::from("value"))
            )]
        ));
    }

    #[test]
    fn parses_record_with_semicolon() {
        let (rest, expr) = parse_record(sp("{ key: value; }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                String::from("key"),
                Expr::Reference(String::from("value"))
            )]
        ));
    }

    #[test]
    fn parses_complex_record() {
        let (rest, expr) = parse_record(sp("{ key: value + other }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                String::from("key"),
                Expr::BinaryOp {
                    op: BinOp::Add,
                    left: Box::new(Expr::Reference(String::from("value"))),
                    right: Box::new(Expr::Reference(String::from("other"))),
                }
            )]
        ));
    }

    #[test]
    fn parses_record_with_space() {
        let (rest, expr) = parse_record(sp("{ key : value }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                String::from("key"),
                Expr::Reference(String::from("value"))
            )]
        ));
    }

    #[test]
    fn parses_record_with_multiple_fields() {
        let (rest, expr) = parse_record(sp("{ key: value; key2: value2 }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("key"),
                    Expr::Reference(String::from("value"))
                ),
                (
                    String::from("key2"),
                    Expr::Reference(String::from("value2"))
                ),
            ]
        ));
    }

    #[test]
    fn parses_record_with_multiple_fields_and_space() {
        let (rest, expr) = parse_record(sp("{ key : value ; key2 : value2 }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("key"),
                    Expr::Reference(String::from("value"))
                ),
                (
                    String::from("key2"),
                    Expr::Reference(String::from("value2"))
                ),
            ]
        ));
    }

    #[test]
    fn parses_record_with_inheritance() {
        let (rest, expr) = parse_record(sp("{ +key }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                String::from("key"),
                Expr::Reference(String::from("key"))
            )]
        ));
    }

    #[test]
    fn fails_on_record_with_inherited_number() {
        assert!(parse_record(sp("{ +5 }")).is_err());
    }

    #[test]
    fn parses_inheritance_of_inf_prefixed_name() {
        let (rest, expr) = parse_record(sp("{ +inf_thing; }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                "inf_thing".to_string(),
                Expr::Reference("inf_thing".to_string())
            )]
        ));
    }

    #[test]
    fn parses_inheritance_of_nan_prefixed_name() {
        let (rest, expr) = parse_record(sp("{ +nan_thing; }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![(
                "nan_thing".to_string(),
                Expr::Reference("nan_thing".to_string())
            )]
        ));
    }

    #[test]
    fn parses_nested_record() {
        let (rest, expr) = parse_record(sp(r#"{ package: { name: "test"; }; }"#)).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("package"),
                    Expr::Record(vec![
                        (
                            String::from("name"),
                            Expr::String(String::from("test"))
                        )
                    ])
                )
            ]
        ));
    }

    #[test]
    fn parses_nested_record_with_list_field() {
        let (rest, expr) = parse_record(sp(r#"
            {
                a: {
                    b: "c";
                    d: [
                        "e"
                    ];
                };
            }
            "#))
        .unwrap();

        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("a"),
                    Expr::Record(vec![
                        (
                            String::from("b"),
                            Expr::String(String::from("c"))
                        ),
                        (
                            String::from("d"),
                            Expr::List(vec![
                                Expr::String(String::from("e"))
                            ])
                        )
                    ])
                )
            ]
        ));
    }

    #[test]
    fn parses_two_nested_records() {
        let (rest, expr) = parse_record(sp(r#"
            {
                a: {
                    x: 1;
                };

                b: {
                    y: 2;
                };
            }
            "#))
        .unwrap();

        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("a"),
                    Expr::Record(vec![
                        (
                            String::from("x"),
                            Expr::Number(1.0)
                        )
                    ])
                ),
                (
                    String::from("b"),
                    Expr::Record(vec![
                        (
                            String::from("y"),
                            Expr::Number(2.0)
                        )
                    ])
                )
            ]
        ));
    }

    #[test]
    fn parses_record_with_list_field() {
        let (rest, expr) = parse_record(sp(r#"{ authors: ["user1"]; }"#)).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("authors"),
                    Expr::List(vec![
                        Expr::String(String::from("user1"))
                    ])
                )
            ]
        ));
    }

    #[test]
    fn fails_on_record_with_empty_inherit() {
        assert!(parse_record(sp("{ + ; key: value}")).is_err());
    }

    #[test]
    fn fails_on_record_with_space_before_inherit() {
        assert!(parse_record(sp("{ + var }")).is_err());
    }

    #[test]
    fn parses_mixed_record() {
        let (rest, expr) = parse_record(sp("{ +key; key2: value2 }")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            expr,
            Expr::Record(v) if v == vec![
                (
                    String::from("key"),
                    Expr::Reference(String::from("key"))
                ),
                (
                    String::from("key2"),
                    Expr::Reference(String::from("value2"))
                )
            ]
        ));
    }

    #[test]
    fn parses_empty_record() {
        let (rest, expr) = parse_record(sp("{}")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(expr, Expr::Record(v) if v.is_empty()));
    }

    #[test]
    fn fails_on_record_with_bad_field() {
        assert!(parse_record(sp("{ key value }")).is_err());
    }

    #[test]
    fn parses_binding() {
        let (rest, stmt) = parse_binding(sp("a = 5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            stmt,
            Statement::Bind { name, value }
                if name == "a" && value == Expr::Number(5.0)
        ));
    }

    #[test]
    fn binding_leaves_trailing_comma_unconsumed() {
        let (rest, _stmt) = parse_binding(sp("a = 5,")).unwrap();
        assert_eq!(*rest.fragment(), ",");
    }

    #[test]
    fn parses_binding_with_reference_value() {
        let (rest, stmt) = parse_binding(sp("b = a")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            stmt,
            Statement::Bind { name, value }
                if name == "b" && value == Expr::Reference(String::from("a"))
        ));
    }

    #[test]
    fn fails_on_binding_without_equals() {
        assert!(parse_binding(sp("a 5")).is_err());
    }

    #[test]
    fn parses_export() {
        let (rest, stmt) = parse_export(sp("-> 5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Number(5.0)));
    }

    #[test]
    fn parses_export_of_reference() {
        let (rest, stmt) = parse_export(sp("-> colors")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            stmt,
            Statement::Export(v) if v == Expr::Reference("colors".to_string())
        ));
    }

    #[test]
    fn parses_export_with_no_space() {
        let (rest, stmt) = parse_export(sp("->5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Number(5.0)));
    }

    #[test]
    fn fails_on_export_without_arrow() {
        assert!(parse_export(sp("5")).is_err());
    }

    #[test]
    fn statement_dispatches_to_binding() {
        let (rest, stmt) = parse_statement(sp("a = 5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(
            stmt,
            Statement::Bind { name, value }
                if name == "a" && value == Expr::Number(5.0)
        ));
    }

    #[test]
    fn statement_dispatches_to_export() {
        let (rest, stmt) = parse_statement(sp("-> 5")).unwrap();
        assert_eq!(*rest.fragment(), "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Number(5.0)));
    }

    #[test]
    fn fails_on_garbage_statement() {
        assert!(parse_statement(sp("!!! not valid")).is_err());
    }

    #[test]
    fn parses_non_flat_program() {
        let src = r#"
            string_flag = "hello world",
            border_weight = 15,
            boolean_flag = false,

            config = {
                +string_flag;
                +border_weight;
                +boolean_flag;
            },

            -> config,
            "#;

        let (rest, program) = parse_program(src).unwrap();
        assert_eq!(rest.fragment().trim(), "");
        assert_eq!(program.len(), 5);
    }

    #[test]
    fn parses_program() {
        let src = r#"
            kipc = "/path/to/kipc",
            margin = 4,
            -> margin,
            "#;

        let (rest, program) = parse_program(src).unwrap();
        assert_eq!(rest.fragment().trim(), "");
        assert_eq!(program.len(), 3);
    }

    #[test]
    fn fails_on_program_with_syntax_error() {
        let src = r#"
            kipc = "/path/to/kipc",
            margin = 4,
            -> { +kipc; + margin; },
            "#;

        assert!(parse_program(src).is_err());
    }

    #[test]
    fn parses_simple_binop() {
        let src = sp(r#"1 + 1"#);
        let (rest, expr) = parse_expr(src).unwrap();
        assert_eq!(rest.fragment().trim(), "");
        assert_eq!(
            expr,
            Expr::BinaryOp {
                op: BinOp::Add,
                left: Box::new(Expr::Number(1.0)),
                right: Box::new(Expr::Number(1.0))
            }
        );
    }

    #[test]
    fn parses_mixed_binop() {
        let src = sp(r#"2 * 3 + 4"#);
        let (rest, expr) = parse_expr(src).unwrap();
        assert_eq!(rest.fragment().trim(), "");
        assert_eq!(
            expr,
            Expr::BinaryOp {
                op: BinOp::Add,
                left: Box::new(Expr::BinaryOp {
                    op: BinOp::Mul,
                    left: Box::new(Expr::Number(2.0)),
                    right: Box::new(Expr::Number(3.0))
                }),
                right: Box::new(Expr::Number(4.0))
            }
        );
    }

    #[test]
    fn parses_other_mixed_binop() {
        let src = sp(r#"2 + 3 + 4"#);
        let (rest, expr) = parse_expr(src).unwrap();
        assert_eq!(rest.fragment().trim(), "");
        assert_eq!(
            expr,
            Expr::BinaryOp {
                op: BinOp::Add,
                left: Box::new(Expr::BinaryOp {
                    op: BinOp::Add,
                    left: Box::new(Expr::Number(2.0)),
                    right: Box::new(Expr::Number(3.0))
                }),
                right: Box::new(Expr::Number(4.0))
            }
        );
    }

    #[test]
    fn parses_string_binop() {
        let src = sp(r#""hello" + " world""#);
        let (rest, expr) = parse_expr(src).unwrap();
        assert_eq!(rest.fragment().trim(), "");
        assert_eq!(
            expr,
            Expr::BinaryOp {
                op: BinOp::Add,
                left: Box::new(Expr::String(String::from("hello"))),
                right: Box::new(Expr::String(String::from(" world")))
            }
        );
    }
}

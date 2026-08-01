use nom::branch::alt;
use nom::bytes::complete::escaped_transform;
use nom::bytes::complete::tag;
use nom::character::complete::alpha1;
use nom::character::complete::alphanumeric0;
use nom::character::complete::char;
use nom::character::complete::digit1;
use nom::character::complete::multispace0;
use nom::character::complete::none_of;
use nom::combinator::map;
use nom::combinator::map_res;
use nom::combinator::peek;
use nom::combinator::recognize;
use nom::combinator::value;
use nom::multi::many0;
use nom::multi::separated_list0;
use nom::sequence::delimited;
use nom::sequence::pair;
use nom::sequence::preceded;
use nom::sequence::separated_pair;
use nom::sequence::terminated;
use nom::{IResult, Parser};

use crate::types::Expr;
use crate::types::Program;
use crate::types::Statement;

fn ws<'a, F, O>(inner: F) -> impl Parser<&'a str, Output = O, Error = nom::error::Error<&'a str>>
where
    F: Parser<&'a str, Output = O, Error = nom::error::Error<&'a str>>,
{
    delimited(multispace0, inner, multispace0)
}

fn identifier(input: &str) -> IResult<&str, &str> {
    recognize(pair(alpha1, alphanumeric0)).parse(input)
}

pub(crate) fn parse_number(input: &str) -> IResult<&str, Expr> {
    map_res(digit1, |s: &str| s.parse::<f64>().map(Expr::Number)).parse(input)
}

pub(crate) fn parse_string(input: &str) -> IResult<&str, Expr> {
    map(
        delimited(char('"'), parse_string_inner, char('"')),
        Expr::String,
    )
    .parse(input)
}

fn parse_string_inner(input: &str) -> IResult<&str, String> {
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

pub(crate) fn parse_reference(input: &str) -> IResult<&str, Expr> {
    map(identifier, |s: &str| Expr::Reference(s.to_string())).parse(input)
}

pub(crate) fn parse_list(input: &str) -> IResult<&str, Expr> {
    delimited(char('['), parse_elements, char(']')).parse(input)
}

fn parse_elements(input: &str) -> IResult<&str, Expr> {
    map(separated_list0(ws(char(',')), parse_atom), Expr::List).parse(input)
}

pub(crate) fn parse_record(input: &str) -> IResult<&str, Expr> {
    map(
        delimited(
            ws(char('{')),
            separated_list0(ws(char(';')), parse_field),
            ws(char('}')),
        ),
        Expr::Record,
    )
    .parse(input)
}

fn parse_field(input: &str) -> IResult<&str, (String, Expr)> {
    alt((
        map(preceded(char('+'), identifier), |n: &str| {
            (n.to_string(), Expr::Reference(n.to_string()))
        }),
        map(
            separated_pair(identifier, ws(char(':')), parse_atom),
            |(k, v)| (k.to_string(), v),
        ),
    ))
    .parse(input)
}

fn parse_atom(input: &str) -> IResult<&str, Expr> {
    alt((
        parse_number,
        parse_string,
        parse_reference,
        parse_list,
        parse_record,
    ))
    .parse(input)
}

pub(crate) fn parse_binding(input: &str) -> IResult<&str, Statement> {
    map(
        separated_pair(identifier, ws(char('=')), parse_atom),
        |(k, v)| Statement::Bind {
            name: k.to_string(),
            value: v,
        },
    )
    .parse(input)
}

pub(crate) fn parse_export(input: &str) -> IResult<&str, Statement> {
    map(preceded(ws(tag("->")), parse_atom), Statement::Export).parse(input)
}

pub(crate) fn parse_import(input: &str) -> IResult<&str, Statement> {
    map(
        separated_pair(
            identifier,
            ws(tag("<-")),
            delimited(char('"'), parse_string_inner, char('"')),
        ),
        |(k, v)| Statement::Import {
            name: k.to_string(),
            path: v,
        },
    )
    .parse(input)
}

pub(crate) fn parse_statement(input: &str) -> IResult<&str, Statement> {
    alt((parse_binding, parse_export, parse_import)).parse(input)
}

pub(crate) fn parse_program(input: &str) -> IResult<&str, Program> {
    many0(ws(terminated(parse_statement, ws(char(','))))).parse(input)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_number() {
        let (rest, expr) = parse_number("5").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(expr, Expr::Number(n) if n == 5.0));
    }

    #[test]
    fn parses_string() {
        let (rest, expr) = parse_string(r#""hello 1234 this is my string""#).unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::String(s) if s == String::from("hello 1234 this is my string"))
        );
    }

    #[test]
    fn parses_escaped_string() {
        let (rest, expr) = parse_string(r#""hello \\ world""#).unwrap();
        assert_eq!(rest, "");
        assert!(matches!(expr, Expr::String(s) if s == "hello \\ world"));
    }

    #[test]
    fn parses_empty_string() {
        let (rest, expr) = parse_string(r#""""#).unwrap();
        assert_eq!(rest, "");
        assert!(matches!(expr, Expr::String(s) if s == ""));
    }

    #[test]
    fn parses_reference() {
        let (rest, expr) = parse_reference("a").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(expr, Expr::Reference(r) if r == "a"));
    }

    #[test]
    fn parses_reference_with_trailing() {
        let (rest, expr) = parse_reference("a trailing").unwrap();
        assert_eq!(rest, " trailing");
        assert!(matches!(expr, Expr::Reference(r) if r == "a"));
    }

    #[test]
    fn fails_on_reference_with_digit_start() {
        assert!(parse_reference("5a").is_err());
    }

    #[test]
    fn parses_list() {
        let (rest, expr) = parse_list(r#"["a string", 123, idents, "another string"]"#).unwrap();
        assert_eq!(rest, "");
        assert!(matches!(expr, Expr::List(v) if v == vec![
            Expr::String("a string".to_string()),
            Expr::Number(123.0),
            Expr::Reference("idents".to_string()),
            Expr::String("another string".to_string()),
        ]));
    }

    #[test]
    fn fails_on_list_with_bad_element() {
        assert!(parse_list(r#"["a string", 123, 5idents, "another string"]"#).is_err());
    }

    #[test]
    fn parses_record() {
        let (rest, expr) = parse_record("{ key: value }").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::Record(v) if v == vec![(String::from("key"), Expr::Reference(String::from("value")))])
        );
    }

    #[test]
    fn parses_record_with_space() {
        let (rest, expr) = parse_record("{ key : value }").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::Record(v) if v == vec![(String::from("key"), Expr::Reference(String::from("value")))])
        );
    }

    #[test]
    fn parses_record_with_multiple_fields() {
        let (rest, expr) = parse_record("{ key: value; key2: value2 }").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::Record(v) if v == vec![(String::from("key"), Expr::Reference(String::from("value"))),
            (String::from("key2"), Expr::Reference(String::from("value2")))
                    ])
        );
    }

    #[test]
    fn parses_record_with_multiple_fields_and_space() {
        let (rest, expr) = parse_record("{ key : value ; key2 : value2 }").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::Record(v) if v == vec![(String::from("key"), Expr::Reference(String::from("value"))),
            (String::from("key2"), Expr::Reference(String::from("value2")))
                    ])
        );
    }

    #[test]
    fn parses_record_with_inheritance() {
        let (rest, expr) = parse_record("{ +key }").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::Record(v) if v == vec![(String::from("key"), Expr::Reference(String::from("key")))])
        );
    }

    #[test]
    fn fails_on_record_with_empty_inherit() {
        assert!(parse_record("{ + ; key: value}").is_err());
    }

    #[test]
    fn parses_mixed_record() {
        let (rest, expr) = parse_record("{ +key; key2: value2 }").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(expr, Expr::Record(v) if v == vec![(String::from("key"), Expr::Reference(String::from("key"))),
            (String::from("key2"), Expr::Reference(String::from("value2")))
            ])
        );
    }

    #[test]
    fn parses_empty_record() {
        let (rest, expr) = parse_record("{}").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(expr, Expr::Record(v) if v == vec![
        ]));
    }

    #[test]
    fn fails_on_record_with_bad_field() {
        assert!(parse_record("{ key value }").is_err());
    }

    #[test]
    fn parses_binding() {
        let (rest, stmt) = parse_binding("a = 5").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(stmt, Statement::Bind { name, value } if (name.clone(), value.clone()) == (String::from("a"), Expr::Number(5.0)))
        );
    }

    #[test]
    fn binding_leaves_trailing_comma_unconsumed() {
        let (rest, _stmt) = parse_binding("a = 5,").unwrap();
        assert_eq!(rest, ",");
    }

    #[test]
    fn parses_binding_with_reference_value() {
        let (rest, stmt) = parse_binding("b = a").unwrap();
        assert_eq!(rest, "");
        assert!(
            matches!(stmt, Statement::Bind { name, value } if (name.clone(), value.clone()) == (String::from("b"), Expr::Reference(String::from("a"))))
        );
    }

    #[test]
    fn fails_on_binding_without_equals() {
        assert!(parse_binding("a 5").is_err());
    }

    #[test]
    fn parses_export() {
        let (rest, stmt) = parse_export("-> 5").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Number(5.0)));
    }

    #[test]
    fn parses_export_of_reference() {
        let (rest, stmt) = parse_export("-> colors").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Reference("colors".to_string())));
    }

    #[test]
    fn parses_export_with_no_space() {
        let (rest, stmt) = parse_export("->5").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Number(5.0)));
    }

    #[test]
    fn fails_on_export_without_arrow() {
        assert!(parse_export("5").is_err());
    }

    #[test]
    fn parses_import() {
        let (rest, stmt) = parse_import(r#"colors <- "colors.wrl""#).unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Import { name, path }
        if name == "colors" && path == "colors.wrl"));
    }

    #[test]
    fn parses_import_with_no_space() {
        let (rest, stmt) = parse_import(r#"colors<-"colors.wrl""#).unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Import { name, path }
        if name == "colors" && path == "colors.wrl"));
    }

    #[test]
    fn fails_on_import_without_arrow() {
        assert!(parse_import(r#"colors "colors.wrl""#).is_err());
    }

    #[test]
    fn statement_dispatches_to_binding() {
        let (rest, stmt) = parse_statement("a = 5").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Bind { name, value }
        if name == "a" && value == Expr::Number(5.0)));
    }

    #[test]
    fn statement_dispatches_to_export() {
        let (rest, stmt) = parse_statement("-> 5").unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Export(v) if v == Expr::Number(5.0)));
    }

    #[test]
    fn statement_dispatches_to_import() {
        let (rest, stmt) = parse_statement(r#"colors <- "colors.wrl""#).unwrap();
        assert_eq!(rest, "");
        assert!(matches!(stmt, Statement::Import { name, path }
        if name == "colors" && path == "colors.wrl"));
    }

    #[test]
    fn fails_on_garbage_statement() {
        assert!(parse_statement("!!! not valid").is_err());
    }

    #[test]
    fn parses_program() {
        let src = r#"
        kipc = "/path/to/kipc",
        margin = 4,
        colors <- "colors.wrl",
        -> margin,
    "#;
        let (rest, program) = parse_program(src).unwrap();
        assert_eq!(rest.trim(), "");
        assert_eq!(program.len(), 4);
    }
}

use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use indexmap::IndexMap;
use petgraph::{Graph, algo::toposort, graph::NodeIndex};

use crate::{
    error::{
        Error,
        EvalError::{self, ManyExports, NoExport, NoReference},
    },
    types::{BinOp, Expr, Program, Statement, Value},
};

fn bindings_from_program(p: &Program) -> Vec<&Statement> {
    p.iter()
        .filter(|s| matches!(s, Statement::Bind { .. }))
        .collect()
}

fn exports_from_program(p: &Program) -> Vec<&Statement> {
    p.iter()
        .filter(|s| matches!(s, Statement::Export(_)))
        .collect()
}

fn get_export(p: &Program) -> Result<&Expr, Error> {
    let exports = exports_from_program(p);
    match exports.as_slice() {
        [Statement::Export(e)] => Ok(e),
        [] => Err(Error::Eval(NoExport)),
        _ => Err(Error::Eval(ManyExports(exports.len()))),
    }
}

pub(crate) fn eval_program(p: &Program) -> Result<Value, Error> {
    let mut scope: HashMap<String, Value> = HashMap::new();

    let bindings = bindings_from_program(p);
    let export = get_export(p)?;

    let graph = dependency_graph(p)?;
    let order = sorted_dependency_graph(&graph)?;

    let names: Vec<&String> = order.iter().map(|idx| &graph[*idx]).collect();

    for name in names {
        let bind = bindings
            .iter()
            .find(|s| matches!(s, Statement::Bind { name: n, .. } if n == name ))
            .ok_or_else(|| Error::Eval(NoReference(name.clone())))?;

        if let Statement::Bind {
            name: inner_name,
            value,
        } = bind
        {
            scope.insert(inner_name.to_string(), eval_expr(value, &scope)?);
        } else {
            unreachable!()
        }
    }

    eval_expr(export, &scope)
}

fn eval_expr(expr: &Expr, scope: &HashMap<String, Value>) -> Result<Value, Error> {
    match expr {
        Expr::Number(n) => Ok(Value::Number(*n)),
        Expr::String(s) => Ok(Value::String(s.clone())),
        Expr::Reference(n) => {
            let value = scope
                .get(n)
                .ok_or_else(|| Error::Eval(NoReference(n.to_string())))?
                .clone();
            Ok(value)
        }
        Expr::List(v) => {
            let values: Result<Vec<Value>, Error> = v.iter().map(|e| eval_expr(e, scope)).collect();
            Ok(Value::List(values?))
        }
        Expr::Record(v) => {
            let result: Result<IndexMap<String, Value>, Error> = v
                .iter()
                .map(|(key, value_expr)| {
                    let value = eval_expr(value_expr, scope)?;
                    Ok((key.clone(), value))
                })
                .collect();
            Ok(Value::Record(result?))
        }
        Expr::BinaryOp { left, right, op } => {
            let left_value = eval_expr(left, scope)?;
            let right_value = eval_expr(right, scope)?;
            let bop = || {
                Err(Error::Eval(EvalError::BadOperands {
                    op: *op,
                    left: left_value.to_string(),
                    right: right_value.to_string(),
                }))
            };

            match op {
                BinOp::Add => match (&left_value, &right_value) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a + b)),
                    (Value::String(a), Value::String(b)) => Ok(Value::String(format!("{a}{b}"))),
                    _ => bop(),
                },
                BinOp::Sub => match (&left_value, &right_value) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a - b)),
                    _ => bop(),
                },
                BinOp::Mul => match (&left_value, &right_value) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a * b)),
                    _ => bop(),
                },
                BinOp::Div => match (&left_value, &right_value) {
                    (Value::Number(a), Value::Number(b)) => Ok(Value::Number(a / b)),
                    _ => bop(),
                },
            }
        }
        Expr::Bool(b) => Ok(Value::Bool(*b)),
    }
}

fn sorted_dependency_graph(g: &Graph<String, ()>) -> Result<Vec<NodeIndex>, Error> {
    toposort(g, None).map_err(|c| Error::Eval(EvalError::Cycle(g[c.node_id()].clone())))
}

fn dependency_graph(p: &Program) -> Result<Graph<String, ()>, Error> {
    let mut graph = Graph::<String, ()>::new();
    let mut indices = HashMap::<String, NodeIndex>::new();

    for b in bindings_from_program(p) {
        if let Statement::Bind { name, .. } = b {
            let idx = graph.add_node(name.to_string());
            indices.insert(name.to_string(), idx);
        } else {
            unreachable!("theres a bug to fix somewhere")
        }
    }

    for b in bindings_from_program(p) {
        if let Statement::Bind { name, value } = b {
            let deps = free_vars(value);
            for d in deps {
                let &dep = indices.get(&d).ok_or_else(|| Error::Eval(NoReference(d)))?;
                let var = indices[name];
                graph.add_edge(dep, var, ());
            }
        } else {
            unreachable!("theres a bug to fix somewhere")
        }
    }

    Ok(graph)
}

fn free_vars(expr: &Expr) -> HashSet<String> {
    match expr {
        Expr::Number(_) => HashSet::new(),
        Expr::String(_) => HashSet::new(),
        Expr::Bool(_) => HashSet::new(),
        Expr::Reference(n) => HashSet::from([n.to_string()]),
        Expr::List(items) => items.iter().flat_map(free_vars).collect(),
        Expr::Record(fields) => fields.iter().flat_map(|(_, v)| free_vars(v)).collect(),
        Expr::BinaryOp { left, right, .. } => free_vars(left)
            .into_iter()
            .chain(free_vars(right))
            .collect(),
    }
}

mod tests {
    use std::collections::HashMap;

    use indexmap::IndexMap;
    use petgraph::algo::toposort;

    use crate::{
        error::{Error, EvalError},
        eval::{dependency_graph, eval_expr, eval_program, sorted_dependency_graph},
        parse::parse_program,
        types::{BinOp, Expr, Value},
    };

    #[test]
    fn dependency_list_orders_simple_chain() {
        let (_, p) = parse_program("a = 5, b = a, -> b,").unwrap();
        let graph = dependency_graph(&p).unwrap();
        let sorted = sorted_dependency_graph(&graph).unwrap();

        let names: Vec<&String> = sorted.iter().map(|idx| &graph[*idx]).collect();
        let a_pos = names.iter().position(|n| *n == "a").unwrap();
        let b_pos = names.iter().position(|n| *n == "b").unwrap();

        assert!(
            a_pos < b_pos,
            "a should come before b, got order: {:?}",
            names
        );
    }

    #[test]
    fn dependency_list_handles_no_dependencies() {
        let (_, p) = parse_program("a = 5, b = 6, -> a,").unwrap();
        let graph = dependency_graph(&p).unwrap();
        let sorted = sorted_dependency_graph(&graph).unwrap();

        assert_eq!(sorted.len(), 2);
    }

    #[test]
    fn dependency_list_fails_on_undefined_reference() {
        let (_, p) = parse_program("a = b, -> a,").unwrap();
        let result = dependency_graph(&p);
        assert!(result.is_err());
    }

    #[test]
    fn dependency_list_orders_longer_chain() {
        let (_, p) = parse_program("a = 5, b = a, c = b, -> c,").unwrap();
        let graph = dependency_graph(&p).unwrap();
        let sorted = sorted_dependency_graph(&graph).unwrap();

        let names: Vec<&String> = sorted.iter().map(|idx| &graph[*idx]).collect();
        let a_pos = names.iter().position(|n| *n == "a").unwrap();
        let b_pos = names.iter().position(|n| *n == "b").unwrap();
        let c_pos = names.iter().position(|n| *n == "c").unwrap();

        assert!(
            a_pos < b_pos && b_pos < c_pos,
            "expected a, b, c order, got: {:?}",
            names
        );
    }

    #[test]
    fn dependency_list_detects_cycle() {
        let (_, p) = parse_program("a = b, b = a, -> a,").unwrap();
        let graph = dependency_graph(&p).unwrap();
        let result = toposort(&graph, None);
        assert!(result.is_err());
    }

    #[test]
    fn evals_number() {
        let scope = HashMap::new();
        assert_eq!(
            eval_expr(&Expr::Number(5.0), &scope).unwrap(),
            Value::Number(5.0)
        );
    }

    #[test]
    fn evals_reference() {
        let mut scope = HashMap::new();
        scope.insert("a".to_string(), Value::Number(5.0));
        let result = eval_expr(&Expr::Reference("a".to_string()), &scope);
        assert_eq!(result.unwrap(), Value::Number(5.0));
    }

    #[test]
    fn fails_on_self_referential_dependency() {
        let input = "a = a, -> a,";

        let (_, program) = parse_program(input).unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::Cycle(_)))),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_cyclic_dependency() {
        let input = r#"
        a = b,
        b = a,
	-> [a, b],
    "#;

        let (_, program) = parse_program(input).unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::Cycle(_)))),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_three_node_cycle() {
        let input = r#"
a = b,
b = c,
c = a,
-> [a, b, c],
    "#;

        let (_, program) = parse_program(input).unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::Cycle(_)))),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_cycle_among_valid_bindings() {
        let input = r#"
x = 1,
y = 2,
a = b,
b = a,
-> [x, y, a],
"#;

        let (_, program) = parse_program(input).unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::Cycle(_)))),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_undefined_reference() {
        let scope = HashMap::new();
        let result = eval_expr(&Expr::Reference("missing".to_string()), &scope);
        assert!(result.is_err());
    }

    #[test]
    fn evals_list_of_numbers() {
        let scope = HashMap::new();
        let expr = Expr::List(vec![Expr::Number(1.0), Expr::Number(2.0)]);
        let result = eval_expr(&expr, &scope);
        assert_eq!(
            result.unwrap(),
            Value::List(vec![Value::Number(1.0), Value::Number(2.0)])
        );
    }

    #[test]
    fn evals_record() {
        let scope = HashMap::new();
        let expr = Expr::Record(vec![("a".to_string(), Expr::Number(5.0))]);
        let result = eval_expr(&expr, &scope);
        let mut expected = IndexMap::new();
        expected.insert("a".to_string(), Value::Number(5.0));
        assert_eq!(result.unwrap(), Value::Record(expected));
    }

    #[test]
    fn evals_addition() {
        let scope = HashMap::new();
        let expr = Expr::BinaryOp {
            op: BinOp::Add,
            left: Box::new(Expr::Number(5.0)),
            right: Box::new(Expr::Number(3.0)),
        };
        assert_eq!(eval_expr(&expr, &scope).unwrap(), Value::Number(8.0));
    }

    #[test]
    fn fails_on_bad_addition() {
        let scope = HashMap::new();
        let expr = Expr::BinaryOp {
            op: BinOp::Add,
            left: Box::new(Expr::Number(5.0)),
            right: Box::new(Expr::String(String::from("hi"))),
        };
        let result = eval_expr(&expr, &scope);

        assert!(
            matches!(
                result,
                Err(Error::Eval(EvalError::BadOperands { op: BinOp::Add, .. }))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_bad_subtraction() {
        let scope = HashMap::new();
        let expr = Expr::BinaryOp {
            op: BinOp::Sub,
            left: Box::new(Expr::String(String::from("a"))),
            right: Box::new(Expr::String(String::from("b"))),
        };
        let result = eval_expr(&expr, &scope);

        assert!(
            matches!(
                result,
                Err(Error::Eval(EvalError::BadOperands { op: BinOp::Sub, .. }))
            ),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_bad_multiplication() {
        let scope = HashMap::new();
        let expr = Expr::BinaryOp {
            op: BinOp::Mul,
            left: Box::new(Expr::Number(5.0)),
            right: Box::new(Expr::String(String::from("hi"))),
        };
        assert!(eval_expr(&expr, &scope).is_err());
    }

    #[test]
    fn evals_string_concat() {
        let scope = HashMap::new();
        let expr = Expr::BinaryOp {
            op: BinOp::Add,
            left: Box::new(Expr::String("a".to_string())),
            right: Box::new(Expr::String("b".to_string())),
        };
        assert_eq!(
            eval_expr(&expr, &scope).unwrap(),
            Value::String("ab".to_string())
        );
    }

    #[test]
    fn fails_on_invalid_operands() {
        let scope = HashMap::new();
        let expr = Expr::BinaryOp {
            op: BinOp::Add,
            left: Box::new(Expr::Number(5.0)),
            right: Box::new(Expr::String("a".to_string())),
        };
        assert!(eval_expr(&expr, &scope).is_err());
    }

    #[test]
    fn evaluates_full_program() {
        let src = r#"
        padding = margin,
        margin = 4,
        greeting = "hello world",
        -> { +margin; +padding; +greeting },
    "#;
        let (_, p) = parse_program(src).unwrap();
        let result = eval_program(&p).unwrap();

        let mut expected = IndexMap::new();
        expected.insert("margin".to_string(), Value::Number(4.0));
        expected.insert("padding".to_string(), Value::Number(4.0));
        expected.insert(
            "greeting".to_string(),
            Value::String("hello world".to_string()),
        );

        assert_eq!(result, Value::Record(expected));
    }

    #[test]
    fn evaluates_program_with_binops() {
        let src = r#"
        padding = margin * 2,
        margin = 4,
        greeting = "hello" + " world",
        record = { combined: padding + margin },
        -> { +margin; +padding; +greeting; +record },
    "#;
        let (_, p) = parse_program(src).unwrap();
        let result = eval_program(&p).unwrap();

        let mut expected = IndexMap::new();
        expected.insert("margin".to_string(), Value::Number(4.0));
        expected.insert("padding".to_string(), Value::Number(8.0));
        expected.insert(
            "greeting".to_string(),
            Value::String("hello world".to_string()),
        );
        expected.insert(
            "record".to_string(),
            Value::Record({
                let mut res = IndexMap::new();
                res.insert("combined".to_string(), Value::Number(12.0));
                res
            }),
        );

        assert_eq!(result, Value::Record(expected));
    }

    #[test]
    fn evaluates_complex_program() {
        let src = r#"
name = "my-project",
version = "0.1.0",

authors = [
    "user"
],

dependencies = {
    nom: {
        version: "8.0";
    };

    serde: {
        version: "1.0";
        features: [
            "derive"
        ];
    };
},

build = {
    source: "src";
    output: "target";
    debug: "true";
},

package = {
    +name;
    +version;
    +authors;
},

-> {
    +package;
    +dependencies;
    +build;
},
"#;

        let (_, program) = parse_program(src).unwrap();
        let result = eval_program(&program).unwrap();

        let mut expected = IndexMap::new();

        let mut package = IndexMap::new();
        package.insert("name".to_string(), Value::String("my-project".to_string()));
        package.insert("version".to_string(), Value::String("0.1.0".to_string()));
        package.insert(
            "authors".to_string(),
            Value::List(vec![Value::String("user".to_string())]),
        );

        let mut dependencies = IndexMap::new();

        let mut nom = IndexMap::new();
        nom.insert("version".to_string(), Value::String("8.0".to_string()));

        let mut serde = IndexMap::new();
        serde.insert("version".to_string(), Value::String("1.0".to_string()));
        serde.insert(
            "features".to_string(),
            Value::List(vec![Value::String("derive".to_string())]),
        );

        dependencies.insert("nom".to_string(), Value::Record(nom));
        dependencies.insert("serde".to_string(), Value::Record(serde));

        let mut build = IndexMap::new();
        build.insert("source".to_string(), Value::String("src".to_string()));
        build.insert("output".to_string(), Value::String("target".to_string()));
        build.insert("debug".to_string(), Value::String("true".to_string()));

        expected.insert("package".to_string(), Value::Record(package));
        expected.insert("dependencies".to_string(), Value::Record(dependencies));
        expected.insert("build".to_string(), Value::Record(build));

        assert_eq!(result, Value::Record(expected));
    }

    #[test]
    fn fails_on_program_without_export() {
        let input = r#"
        a = 5,
        b = a,
    "#;

        let (_, program) = parse_program(input).unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::NoExport))),
            "{result:?}"
        );
    }

    #[test]
    fn fails_on_many_exports() {
        let (_, program) = parse_program("a = 1, -> a, -> a,").unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::ManyExports(2)))),
            "{result:?}"
        );
    }

    #[test]
    fn no_export_reported_before_cycle() {
        let (_, program) = parse_program("a = b, b = a,").unwrap();
        let result = eval_program(&program);

        assert!(
            matches!(result, Err(Error::Eval(EvalError::NoExport))),
            "{result:?}"
        );
    }
}

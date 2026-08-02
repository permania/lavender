use std::{
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
};

use petgraph::{Graph, graph::NodeIndex};

use crate::types::{Expr, Program, Statement};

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

fn dependency_list(p: &Program) -> Result<Graph<String, ()>, String> {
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
                let &dep = indices
                    .get(&d)
                    .ok_or_else(|| format!("undefined reference: {d}"))?;
                let &var = indices
                    .get(name)
                    .ok_or_else(|| format!("undefined reference: {name}"))?;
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
    use petgraph::algo::toposort;

    use crate::{eval::dependency_list, parse::parse_program};

    #[test]
    fn dependency_list_orders_simple_chain() {
        let (_, p) = parse_program("a = 5, b = a, -> b,").unwrap();
        let graph = dependency_list(&p).unwrap();
        let sorted = toposort(&graph, None).unwrap();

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
        let graph = dependency_list(&p).unwrap();
        let sorted = toposort(&graph, None).unwrap();

        assert_eq!(sorted.len(), 2);
    }

    #[test]
    fn dependency_list_fails_on_undefined_reference() {
        let (_, p) = parse_program("a = b, -> a,").unwrap();
        let result = dependency_list(&p);
        assert!(result.is_err());
    }

    #[test]
    fn dependency_list_orders_longer_chain() {
        let (_, p) = parse_program("a = 5, b = a, c = b, -> c,").unwrap();
        let graph = dependency_list(&p).unwrap();
        let sorted = toposort(&graph, None).unwrap();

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
        let graph = dependency_list(&p).unwrap();
        let result = toposort(&graph, None);
        assert!(result.is_err());
    }
}

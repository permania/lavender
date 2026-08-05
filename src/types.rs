use indexmap::IndexMap;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Value {
    Number(f64),
    String(String),
    Bool(bool),
    List(Vec<Value>),
    Record(IndexMap<String, Value>),
}

#[derive(Debug, Clone)]
pub(crate) enum Statement {
    Bind { name: String, value: Expr },
    Export(Expr),
}

pub(crate) type Field = (String, Expr);
pub(crate) type Program = Vec<Statement>;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Expr {
    Number(f64),
    String(String),
    Bool(bool),
    Reference(String),
    List(Vec<Expr>),
    Record(Vec<Field>),
    BinaryOp {
        op: BinOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
}

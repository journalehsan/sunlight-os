use crate::Value;
#[derive(Clone, Debug)]
pub struct Expr {
    pub kind: E,
    pub pos: usize,
}
#[derive(Clone, Debug)]
pub enum E {
    Literal(Value),
    Id(String),
    This,
    Group(Box<Expr>),
    Unary(String, Box<Expr>),
    Update(Box<Expr>, bool, bool),
    Binary(String, Box<Expr>, Box<Expr>),
    Assign(Box<Expr>, Box<Expr>),
    Conditional(Box<Expr>, Box<Expr>, Box<Expr>),
    Member(Box<Expr>, Box<Expr>),
    Call(Box<Expr>, Vec<Expr>),
    New(Box<Expr>, Vec<Expr>),
    Function(Option<String>, Vec<String>, Code, FunctionKind),
    Object(Vec<(String, Expr)>),
    Array(Vec<Expr>),
}
#[derive(Clone, Debug)]
pub struct Stmt {
    pub kind: S,
    pub pos: usize,
}
#[derive(Clone, Debug)]
pub struct Code {
    pub body: Vec<Stmt>,
    pub vars: Vec<(String, usize)>,
}

pub type Declarations = Vec<(String, Option<Expr>)>;

#[derive(Clone, Debug)]
pub enum S {
    Empty,
    Expr(Expr),
    Block(Vec<Stmt>),
    Decl(bool, Declarations),
    Var(Declarations),
    Function(String, Expr),
    If(Expr, Box<Stmt>, Option<Box<Stmt>>),
    While(Expr, Box<Stmt>),
    For(Option<Box<Stmt>>, Option<Expr>, Option<Expr>, Box<Stmt>),
    ForIn(ForBinding, Expr, Box<Stmt>),
    Return(Option<Expr>),
    Break,
    Continue,
    Throw(Expr),
}

#[derive(Clone, Debug)]
pub enum ForBinding {
    Assignment(Expr),
    Lexical(String, bool),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FunctionKind {
    Ordinary,
    Arrow,
    Method,
}

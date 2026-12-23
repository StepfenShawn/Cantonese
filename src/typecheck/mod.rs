//! Static type-checking for Cantonese.

#![allow(dead_code)]

use std::collections::HashMap;

use crate::ast::*;
use crate::lexer::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Unknown,
    Any,
    Void,
    Bool,
    Int,
    Float,
    String,
    Param(String),
    Named(String, Vec<Type>),
    List(Box<Type>),
    Map(Box<Type>, Box<Type>),
    Func { params: Vec<Type>, ret: Box<Type> },
    Ref(Box<Type>),
    Ptr(Box<Type>),
}

#[derive(Debug, Clone)]
pub struct TypeError {
    pub message: String,
    pub span: Option<Span>,
}

/// Identity of an AST node during one typing pass.
///
/// Nodes are identified by their address in the parsed AST.  Keep the AST
/// alive and un-cloned while consulting a [`TypedProgram`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NodeId(usize);

impl NodeId {
    pub fn of(exp: &Exp) -> Self {
        Self(exp as *const Exp as usize)
    }
}

/// Typed-AST side table: inferred type per AST node, plus diagnostics.
#[derive(Debug, Clone)]
pub struct TypedProgram {
    pub types: HashMap<NodeId, Type>,
    pub errors: Vec<TypeError>,
}

impl TypedProgram {
    /// Type recorded for `exp`, if the checker visited it.
    pub fn type_of(&self, exp: &Exp) -> Option<&Type> {
        self.types.get(&NodeId::of(exp))
    }

    /// Type recorded for `exp`, falling back to `Type::Any`.
    pub fn type_of_or_any(&self, exp: &Exp) -> Type {
        self.type_of(exp).cloned().unwrap_or(Type::Any)
    }

    pub fn has_errors(&self) -> bool {
        !self.errors.is_empty()
    }
}

pub struct TypeChecker {
    scopes: Vec<HashMap<String, Type>>,
    generic_scopes: Vec<HashMap<String, Type>>,
    return_types: Vec<Type>,
    errors: Vec<TypeError>,
    types: HashMap<NodeId, Type>,
}

impl TypeChecker {
    pub fn new() -> Self {
        let root = HashMap::new();
        Self {
            scopes: vec![root],
            generic_scopes: Vec::new(),
            return_types: Vec::new(),
            errors: Vec::new(),
            types: HashMap::new(),
        }
    }

    /// Run the type checker and keep the node-to-type table.
    pub fn check_program_typed(stats: &[Exp]) -> TypedProgram {
        let mut checker = Self::new();
        checker.collect_declarations(stats);
        for stat in stats {
            checker.check(stat);
        }
        TypedProgram {
            types: checker.types,
            errors: checker.errors,
        }
    }

    fn record_type(&mut self, exp: &Exp, ty: &Type) {
        self.types.insert(NodeId::of(exp), ty.clone());
    }

    fn error(&mut self, message: impl Into<String>, span: Option<Span>) {
        self.errors.push(TypeError {
            message: message.into(),
            span,
        });
    }

    fn define(&mut self, name: &str, ty: Type) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), ty);
        }
    }

    fn lookup(&mut self, name: &str, span: Option<Span>) -> Type {
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return ty.clone();
            }
        }
        for scope in self.generic_scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return ty.clone();
            }
        }
        // self.error(format!("未知标识符 `{name}`"), span);
        Type::Any
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn generic_scope(&self, params: &[Exp]) -> HashMap<String, Type> {
        let mut map = HashMap::new();
        for param in params {
            match param {
                Exp::Id(IdExp { name, .. }) => {
                    map.insert(name.clone(), Type::Param(name.clone()));
                }
                Exp::Annotation(AnnotationExp { exp, tyid, .. }) => {
                    if let Exp::Id(IdExp { name, .. }) = &**exp {
                        let ty = self.resolve_type_with(tyid, &map);
                        map.insert(name.clone(), ty);
                    }
                }
                _ => {}
            }
        }
        map
    }

    /// First pass: register functions/classes so forward references resolve.
    fn collect_declarations(&mut self, stats: &[Exp]) {
        for stat in stats {
            match stat {
                Exp::FunctionDef(f) => {
                    self.generic_scopes.push(self.generic_scope(&f.type_params));
                    let params = f.args.iter().map(|a| self.param_type(a).1).collect();
                    let ret = f
                        .return_type
                        .as_ref()
                        .map(|e| self.resolve_type(e))
                        .unwrap_or(Type::Void);
                    self.generic_scopes.pop();
                    if let Some(name) = ident_name(&f.name_exp) {
                        self.define(
                            &name,
                            Type::Func {
                                params,
                                ret: Box::new(ret),
                            },
                        );
                    }
                }
                Exp::ClassDef(c) => {
                    if let Some(name) = ident_name(&c.class_name) {
                        self.define(&name, Type::Named(name.clone(), Vec::new()));
                    }
                }
                _ => {}
            }
        }
    }

    fn param_type(&self, exp: &Exp) -> (Option<String>, Type) {
        match exp {
            Exp::Annotation(AnnotationExp { exp, tyid, .. }) => {
                (ident_name(exp), self.resolve_type(tyid))
            }
            Exp::Id(IdExp { name, .. }) => (Some(name.clone()), Type::Any),
            _ => (None, Type::Any),
        }
    }

    fn resolve_type(&self, exp: &Exp) -> Type {
        let empty = HashMap::new();
        let generics = self.generic_scopes.last().unwrap_or(&empty);
        self.resolve_type_with(exp, generics)
    }

    fn resolve_type_with(&self, exp: &Exp, generics: &HashMap<String, Type>) -> Type {
        let Exp::TypeExp(TypeExp {
            name, type_args, ..
        }) = exp
        else {
            return Type::Unknown;
        };
        if type_args.is_empty() {
            if let Some(ty) = generics.get(name) {
                return ty.clone();
            }
            return match name.as_str() {
                "Int" | "int" | "i64" => Type::Int,
                "Float" | "float" | "f64" => Type::Float,
                "Bool" | "bool" => Type::Bool,
                "String" | "str" | "string" => Type::String,
                "Void" | "void" | "None" | "NoneType" => Type::Void,
                _ => Type::Named(name.clone(), Vec::new()),
            };
        }
        let args: Vec<Type> = type_args
            .iter()
            .map(|a| self.resolve_type_with(a, generics))
            .collect();
        match name.as_str() {
            "List" | "list" => Type::List(Box::new(args.into_iter().next().unwrap_or(Type::Any))),
            "Map" | "map" => {
                let mut it = args.into_iter();
                Type::Map(
                    Box::new(it.next().unwrap_or(Type::Any)),
                    Box::new(it.next().unwrap_or(Type::Any)),
                )
            }
            "Ref" | "ref" => Type::Ref(Box::new(args.into_iter().next().unwrap_or(Type::Any))),
            "Ptr" | "ptr" => Type::Ptr(Box::new(args.into_iter().next().unwrap_or(Type::Any))),
            _ => Type::Named(name.clone(), args),
        }
    }

    fn compatible(&self, expected: &Type, actual: &Type) -> bool {
        use Type::*;
        match (expected, actual) {
            (Unknown, _) | (Any, _) | (_, Unknown) | (_, Any) => true,
            (Param(_), _) | (_, Param(_)) => true,
            (Int, Int) | (Float, Float) | (Bool, Bool) | (String, String) | (Void, Void) => true,
            (Float, Int) => true,
            (List(a), List(b)) => self.compatible(a, b),
            (Map(k1, v1), Map(k2, v2)) => self.compatible(k1, k2) && self.compatible(v1, v2),
            (Ref(a), Ref(b)) => self.compatible(a, b),
            (Ptr(a), Ptr(b)) => self.compatible(a, b),
            (Named(a, aa), Named(b, bb)) => {
                a == b
                    && aa.len() == bb.len()
                    && aa.iter().zip(bb).all(|(x, y)| self.compatible(x, y))
            }
            (
                Func {
                    params: p1,
                    ret: r1,
                },
                Func {
                    params: p2,
                    ret: r2,
                },
            ) => {
                p1.len() == p2.len()
                    && p1.iter().zip(p2).all(|(x, y)| self.compatible(x, y))
                    && self.compatible(r1, r2)
            }
            _ => false,
        }
    }

    fn expect(&mut self, expected: &Type, actual: &Type, span: Option<Span>) {
        if !self.compatible(expected, actual) {
            self.error(
                format!("类型不匹配: 期望 {expected:?}, 实际 {actual:?}"),
                span,
            );
        }
    }

    fn check_function(&mut self, f: &FunctionDefStat) {
        self.generic_scopes.push(self.generic_scope(&f.type_params));
        self.push_scope();
        let consts: Vec<(String, Type)> = f
            .type_params
            .iter()
            .filter_map(|p| match p {
                Exp::Annotation(AnnotationExp { exp, tyid, .. }) => {
                    ident_name(exp).map(|n| (n, self.resolve_type(tyid)))
                }
                Exp::Id(IdExp { name, .. }) => Some((name.clone(), Type::Any)),
                _ => None,
            })
            .collect();
        for (name, ty) in consts {
            self.define(&name, ty);
        }
        for arg in &f.args {
            let (name, ty) = self.param_type(arg);
            self.record_type(arg, &ty);
            if let Exp::Annotation(AnnotationExp { exp, tyid, .. }) = arg {
                self.record_type(exp, &ty);
                self.record_type(tyid, &ty);
            }
            if let Some(name) = name {
                self.define(&name, ty);
            }
        }
        let ret = f
            .return_type
            .as_ref()
            .map(|e| {
                let ty = self.resolve_type(e);
                self.record_type(e, &ty);
                ty
            })
            .unwrap_or(Type::Void);
        self.return_types.push(ret);
        for block in &f.blocks {
            self.check(block);
        }
        self.return_types.pop();
        self.pop_scope();
        self.generic_scopes.pop();
    }

    fn check_assignment(&mut self, vars: &[Exp], exps: &[Exp]) -> Type {
        for (i, var) in vars.iter().enumerate() {
            let rhs = exps.get(i).map(|e| self.check(e)).unwrap_or(Type::Any);
            match var {
                Exp::Annotation(AnnotationExp { exp, tyid, .. }) => {
                    let ty = self.resolve_type(tyid);
                    self.record_type(var, &ty);
                    self.record_type(exp, &ty);
                    self.record_type(tyid, &ty);
                    self.expect(&ty, &rhs, var.pos().copied());
                    if let Some(name) = ident_name(exp) {
                        self.define(&name, ty);
                    }
                }
                Exp::Id(IdExp { name, .. }) => {
                    let old = self.lookup(name, var.pos().copied());
                    if old == Type::Any || old == Type::Unknown {
                        self.define(name, rhs.clone());
                        self.record_type(var, &rhs);
                    } else {
                        self.record_type(var, &old);
                        self.expect(&old, &rhs, var.pos().copied());
                    }
                }
                _ => {
                    self.check(var);
                }
            }
        }
        Type::Void
    }

    fn check(&mut self, exp: &Exp) -> Type {
        let ty = self.check_inner(exp);
        self.record_type(exp, &ty);
        ty
    }

    fn check_inner(&mut self, exp: &Exp) -> Type {
        let span = exp.pos().copied();
        match exp {
            Exp::Null(_) => Type::Any,
            Exp::True(_) | Exp::False(_) => Type::Bool,
            Exp::Numeral(n) => {
                if n.val.contains('.') || n.val.contains('e') || n.val.contains('E') {
                    Type::Float
                } else {
                    Type::Int
                }
            }
            Exp::String(_) => Type::String,
            Exp::Id(IdExp { name, .. }) => match name.as_str() {
                "啱" | "唔啱" => Type::Bool,
                _ => self.lookup(name, span),
            },
            Exp::Parens(ParensExp { exp, .. }) | Exp::Unop(UnopExp { exp, .. }) => self.check(exp),
            Exp::Annotation(AnnotationExp { exp, tyid, .. }) => {
                let ty = self.resolve_type(tyid);
                self.record_type(tyid, &ty);
                let actual = self.check(exp);
                self.expect(&ty, &actual, span);
                ty
            }
            Exp::Concat(ConcatExp { exps, .. }) => {
                for e in exps {
                    self.check(e);
                }
                Type::String
            }
            Exp::List(ListExp { elem_exps, .. }) => {
                let first = elem_exps
                    .first()
                    .map(|e| self.check(e))
                    .unwrap_or(Type::Any);
                for e in elem_exps.iter().skip(1) {
                    self.check(e);
                }
                Type::List(Box::new(first))
            }
            Exp::Map(MapExp { elem_exps, .. }) => {
                for e in elem_exps {
                    self.check(e);
                }
                Type::Map(Box::new(Type::Any), Box::new(Type::Any))
            }
            Exp::Mapping(MappingExp { exp1, exp2, .. }) => {
                Type::Map(Box::new(self.check(exp1)), Box::new(self.check(exp2)))
            }
            Exp::Binop(BinopExp { op, exp1, exp2, .. }) => {
                let left = self.check(exp1);
                let right = self.check(exp2);
                match op.as_str() {
                    "+" | "-" | "*" | "%" if left == Type::Int && right == Type::Int => Type::Int,
                    "+" | "-" | "*" | "/" | "//" | "%" => Type::Float,
                    "and" | "or" => {
                        self.expect(&Type::Bool, &left, span);
                        self.expect(&Type::Bool, &right, span);
                        Type::Bool
                    }
                    "==" | "!=" | "<" | "<=" | ">" | ">=" | "in" => Type::Bool,
                    _ => Type::Any,
                }
            }
            Exp::FuncCall(FuncCallExp {
                prefix_exp, args, ..
            }) => {
                let callee = self.check(prefix_exp);
                let args: Vec<Type> = args.iter().map(|a| self.check(a)).collect();
                if let Type::Func { params, ret } = callee {
                    if params.len() != args.len() {
                        self.error("参数数量唔匹配", span);
                    }
                    for (e, a) in params.iter().zip(&args) {
                        self.expect(e, a, span);
                    }
                    *ret
                } else {
                    Type::Any
                }
            }
            Exp::ListAccess(ListAccessExp {
                prefix_exp,
                key_exp,
                ..
            }) => match self.check(prefix_exp) {
                Type::List(t) => {
                    let key = self.check(key_exp);
                    self.expect(&Type::Int, &key, span);
                    *t
                }
                Type::Map(_, v) => *v,
                Type::String => Type::String,
                _ => Type::Any,
            },
            Exp::Binding(BindingExp { exp1, exp2, .. }) => {
                let ty = self.check(exp2);
                if let Exp::Id(IdExp { name, .. }) = &**exp1 {
                    self.define(name, ty.clone());
                    self.record_type(exp1, &ty);
                } else {
                    self.check(exp1);
                }
                ty
            }
            Exp::AssignStat(a) => self.check_assignment(&a.var_list, &a.exp_list),
            Exp::AssignBlock(a) => self.check_assignment(&a.var_list, &a.exp_list),
            Exp::FunctionDef(f) => {
                self.check_function(f);
                Type::Void
            }
            Exp::ClassDef(c) => {
                self.generic_scopes.push(self.generic_scope(&c.type_params));
                self.push_scope();
                for block in &c.class_blocks {
                    self.check(block);
                }
                self.pop_scope();
                self.generic_scopes.pop();
                Type::Void
            }
            Exp::MethodDef(m) => {
                self.push_scope();
                for arg in &m.args {
                    let (name, ty) = self.param_type(arg);
                    self.record_type(arg, &ty);
                    if let Exp::Annotation(AnnotationExp { exp, tyid, .. }) = arg {
                        self.record_type(exp, &ty);
                        self.record_type(tyid, &ty);
                    }
                    if let Some(name) = name {
                        self.define(&name, ty);
                    }
                }
                for block in &m.class_blocks {
                    self.check(block);
                }
                self.pop_scope();
                Type::Void
            }
            Exp::AttrDef(a) => {
                for attr in &a.attrs_list {
                    if let Exp::Annotation(AnnotationExp { exp, tyid, .. }) = attr {
                        let ty = self.resolve_type(tyid);
                        self.record_type(attr, &ty);
                        self.record_type(tyid, &ty);
                        if let Some(name) = ident_name(exp) {
                            self.record_type(exp, &ty);
                            self.define(&name, ty);
                        }
                    }
                }
                Type::Void
            }
            Exp::If(s) => {
                let cond = self.check(&s.if_exp);
                self.expect(&Type::Bool, &cond, span);
                self.push_scope();
                for b in &s.if_block {
                    self.check(b);
                }
                self.pop_scope();
                for (cond, block) in s.elif_exps.iter().zip(&s.elif_blocks) {
                    let ty = self.check(cond);
                    self.expect(&Type::Bool, &ty, span);
                    for b in block {
                        self.check(b);
                    }
                }
                for block in &s.else_blocks {
                    for b in block {
                        self.check(b);
                    }
                }
                Type::Void
            }
            Exp::While(w) => {
                let cond = self.check(&w.cond_exp);
                self.expect(&Type::Bool, &cond, span);
                self.push_scope();
                for b in &w.blocks {
                    self.check(b);
                }
                self.pop_scope();
                Type::Void
            }
            Exp::For(f) => {
                self.check(&f.from_exp);
                self.check(&f.to_exp);
                self.push_scope();
                self.record_type(&f.var, &Type::Int);
                if let Exp::Id(IdExp { name, .. }) = &*f.var {
                    self.define(name, Type::Int);
                }
                for b in &f.blocks {
                    self.check(b);
                }
                self.pop_scope();
                Type::Void
            }
            Exp::Return(r) => {
                let actual = r.exps.first().map(|e| self.check(e)).unwrap_or(Type::Void);
                if let Some(expected) = self.return_types.last().cloned() {
                    self.expect(&expected, &actual, span);
                }
                Type::Void
            }
            Exp::Print(p) => {
                for arg in &p.args {
                    self.check(arg);
                }
                Type::Void
            }
            _ => Type::Any,
        }
    }
}

fn ident_name(exp: &Exp) -> Option<String> {
    match exp {
        Exp::Id(IdExp { name, .. }) => Some(name.clone()),
        Exp::Annotation(AnnotationExp { exp, .. }) => ident_name(exp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::Lexer;
    use crate::parser::{Parser as CanParser, StatParser};

    fn parse(source: &str) -> Vec<Exp> {
        let mut lexer = Lexer::new("test.cantonese".to_string(), source);
        let tokens = lexer.tokenize_all().unwrap();
        let mut parser = CanParser::new(&tokens, "test.cantonese");
        StatParser::parse_stats(&mut parser).unwrap()
    }

    #[test]
    fn typed_program_records_node_types() {
        let stats = parse("介紹返 a: Int 係 1\n畀我睇下 a + 2 點樣先\n");
        let typed = TypeChecker::check_program_typed(&stats);
        assert!(!typed.has_errors(), "{:?}", typed.errors);

        let Exp::AssignStat(assign) = &stats[0] else {
            panic!("expected assignment stat");
        };
        assert_eq!(typed.type_of(&assign.var_list[0]), Some(&Type::Int));
        assert_eq!(typed.type_of(&assign.exp_list[0]), Some(&Type::Int));

        let Exp::Print(print) = &stats[1] else {
            panic!("expected print stat");
        };
        assert_eq!(typed.type_of(&print.args[0]), Some(&Type::Int));
    }
}

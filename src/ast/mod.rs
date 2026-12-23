//! AST (Abstract Syntax Tree) definitions for the Cantonese language.
#![allow(dead_code)]

use crate::lexer::span::Span;
use crate::lexer::token::Token;

/// Base marker for all expression nodes.
pub trait ExpNode {}

/// `null`
#[derive(Debug, Clone)]
pub struct NullExp {
    pub pos: Option<Span>,
}
impl ExpNode for NullExp {}

/// `True`
#[derive(Debug, Clone)]
pub struct TrueExp {
    pub pos: Option<Span>,
}
impl ExpNode for TrueExp {}

/// `False`
#[derive(Debug, Clone)]
pub struct FalseExp {
    pub pos: Option<Span>,
}
impl ExpNode for FalseExp {}

/// `<*>` (varargs)
#[derive(Debug, Clone)]
pub struct VarArgExp {
    pub pos: Option<Span>,
}
impl ExpNode for VarArgExp {}

/// Numeric literal.
#[derive(Debug, Clone)]
pub struct NumeralExp {
    pub val: String,
    pub pos: Option<Span>,
}
impl ExpNode for NumeralExp {}

/// `<->` string concatenation.
#[derive(Debug, Clone)]
pub struct ConcatExp {
    pub exps: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ConcatExp {}

/// String literal.
#[derive(Debug, Clone)]
pub struct StringExp {
    pub s: String,
    pub pos: Option<Span>,
}
impl ExpNode for StringExp {}

/// List literal expression, e.g. `[a, b, c]`.
#[derive(Debug, Clone)]
pub struct ListExp {
    pub elem_exps: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ListExp {}

/// Map/table literal expression, e.g. `{a, b, c}`.
#[derive(Debug, Clone)]
pub struct MapExp {
    pub elem_exps: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for MapExp {}

/// Unary operation expression, e.g. `-x` or `not x`.
#[derive(Debug, Clone)]
pub struct UnopExp {
    pub op: String,
    pub exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for UnopExp {}

/// Binary operation expression, e.g. `a + b`.
#[derive(Debug, Clone)]
pub struct BinopExp {
    pub op: String,
    pub exp1: Box<Exp>,
    pub exp2: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for BinopExp {}

/// Binding expression, e.g. `a = b`.
#[derive(Debug, Clone)]
pub struct BindingExp {
    pub exp1: Box<Exp>,
    pub exp2: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for BindingExp {}

/// Type annotation expression, e.g. `x: int`.
#[derive(Debug, Clone)]
pub struct AnnotationExp {
    pub exp: Box<Exp>,
    pub tyid: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for AnnotationExp {}

/// Type expression, e.g. `Int`, `List[Int]`, or `Map[Int, Int]`.
#[derive(Debug, Clone)]
pub struct TypeExp {
    pub name: String,
    pub type_args: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for TypeExp {}

/// Mapping expression, e.g. `a ==> b`.
#[derive(Debug, Clone)]
pub struct MappingExp {
    pub exp1: Box<Exp>,
    pub exp2: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for MappingExp {}

/// Identifier expression.
#[derive(Debug, Clone)]
pub struct IdExp {
    pub name: String,
    pub pos: Option<Span>,
}
impl ExpNode for IdExp {}

/// Parenthesised expression: `(exp)`.
#[derive(Debug, Clone)]
pub struct ParensExp {
    pub exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ParensExp {}

/// Object/attribute access expression, e.g. `obj->field` or `obj. field`.
#[derive(Debug, Clone)]
pub struct ObjectAccessExp {
    pub prefix_exp: Box<Exp>,
    pub key_exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ObjectAccessExp {}

/// List/array access expression, e.g. `xs[i]`.
#[derive(Debug, Clone)]
pub struct ListAccessExp {
    pub prefix_exp: Box<Exp>,
    pub key_exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ListAccessExp {}

/// Attribute access expression used as a suffix.
#[derive(Debug, Clone)]
pub struct AttrAccessExp {
    pub key_exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for AttrAccessExp {}

/// Function call expression.
#[derive(Debug, Clone)]
pub struct FuncCallExp {
    pub prefix_exp: Box<Exp>,
    pub args: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for FuncCallExp {}

/// Lambda/anonymous function expression.
#[derive(Debug, Clone)]
pub struct LambdaExp {
    pub id_list: Vec<Exp>,
    pub blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for LambdaExp {}

/// If-else expression.
#[derive(Debug, Clone)]
pub struct IfElseExp {
    pub if_cond_exp: Box<Exp>,
    pub if_exp: Box<Exp>,
    pub else_exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for IfElseExp {}

/// Qualified/nested names expression.
#[derive(Debug, Clone)]
pub struct NamesExp {
    pub child: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for NamesExp {}

/// Meta variable appearing inside macro *blocks* (output side), e.g. `@v`.
#[derive(Debug, Clone)]
pub struct MetaIdExp {
    pub name: String,
    pub pos: Option<Span>,
}
impl ExpNode for MetaIdExp {}

/// `if` expression with optional `elif`/`else` branches.
#[derive(Debug, Clone)]
pub struct IfStat {
    pub if_exp: Box<Exp>,
    pub if_block: Vec<Exp>,
    pub elif_exps: Vec<Exp>,
    pub elif_blocks: Vec<Vec<Exp>>,
    pub else_blocks: Vec<Vec<Exp>>,
    pub pos: Option<Span>,
}
impl ExpNode for IfStat {}

/// Print expression.
#[derive(Debug, Clone)]
pub struct PrintStat {
    pub args: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for PrintStat {}

/// `pass` / empty expression.
#[derive(Debug, Clone)]
pub struct PassStat {
    pub pos: Option<Span>,
}
impl ExpNode for PassStat {}

/// Multi-target assignment expression, e.g. `介紹返 a, b 係 1, 2`.
#[derive(Debug, Clone)]
pub struct AssignStat {
    pub var_list: Vec<Exp>,
    pub exp_list: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for AssignStat {}

/// Multi-variable block assignment expression.
#[derive(Debug, Clone)]
pub struct AssignBlockStat {
    pub var_list: Vec<Exp>,
    pub exp_list: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for AssignBlockStat {}

/// Numeric for-loop expression.
#[derive(Debug, Clone)]
pub struct ForStat {
    pub var: Box<Exp>,
    pub from_exp: Box<Exp>,
    pub to_exp: Box<Exp>,
    pub blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ForStat {}

/// Iterator for-each expression.
#[derive(Debug, Clone)]
pub struct ForEachStat {
    pub id_list: Vec<Exp>,
    pub exp_list: Vec<Exp>,
    pub blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ForEachStat {}

/// While-loop expression.
#[derive(Debug, Clone)]
pub struct WhileStat {
    pub cond_exp: Box<Exp>,
    pub blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for WhileStat {}

/// Function definition expression.
#[derive(Debug, Clone)]
pub struct FunctionDefStat {
    pub name_exp: Box<Exp>,
    pub type_params: Vec<Exp>,
    pub args: Vec<Exp>,
    pub blocks: Vec<Exp>,
    pub return_type: Option<Box<Exp>>,
    pub pos: Option<Span>,
}
impl ExpNode for FunctionDefStat {}

/// Function type signature definition expression.
#[derive(Debug, Clone)]
pub struct FuncTypeDefStat {
    pub func_name: Box<Exp>,
    pub args_type: Vec<Exp>,
    pub return_type: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for FuncTypeDefStat {}

/// Method definition expression.
#[derive(Debug, Clone)]
pub struct MethodDefStat {
    pub name_exp: Box<Exp>,
    pub args: Vec<Exp>,
    pub class_blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for MethodDefStat {}

/// Attribute definition expression.
#[derive(Debug, Clone)]
pub struct AttrDefStat {
    pub attrs_list: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for AttrDefStat {}

/// Class definition expression.
#[derive(Debug, Clone)]
pub struct ClassDefStat {
    pub class_name: Box<Exp>,
    pub type_params: Vec<Exp>,
    pub class_extend: Vec<Exp>,
    pub class_blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ClassDefStat {}

/// Import expression.
#[derive(Debug, Clone)]
pub struct ImportStat {
    pub names: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ImportStat {}

/// Raise/throw expression.
#[derive(Debug, Clone)]
pub struct RaiseStat {
    pub name_exp: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for RaiseStat {}

/// Try-except-finally expression.
#[derive(Debug, Clone)]
pub struct TryStat {
    pub try_blocks: Vec<Exp>,
    pub except_exps: Vec<Exp>,
    pub except_blocks: Vec<Vec<Exp>>,
    pub finally_blocks: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for TryStat {}

/// Global declaration expression.
#[derive(Debug, Clone)]
pub struct GlobalStat {
    pub idlist: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for GlobalStat {}

/// Break expression.
#[derive(Debug, Clone)]
pub struct BreakStat {
    pub pos: Option<Span>,
}
impl ExpNode for BreakStat {}

/// Continue expression.
#[derive(Debug, Clone)]
pub struct ContinueStat {
    pub pos: Option<Span>,
}
impl ExpNode for ContinueStat {}

/// Type declaration expression.
#[derive(Debug, Clone)]
pub struct TypeStat {
    pub exps: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for TypeStat {}

/// Assert expression.
#[derive(Debug, Clone)]
pub struct AssertStat {
    pub exps: Box<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for AssertStat {}

/// Return expression.
#[derive(Debug, Clone)]
pub struct ReturnStat {
    pub exps: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for ReturnStat {}

/// Delete expression.
#[derive(Debug, Clone)]
pub struct DelStat {
    pub exps: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for DelStat {}

/// Shell/command expression.
#[derive(Debug, Clone)]
pub struct CmdStat {
    pub args: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for CmdStat {}

/// Method call expression used as a suffix statement.
#[derive(Debug, Clone)]
pub struct MethodCallStat {
    pub name_exp: Box<Exp>,
    pub method: Box<Exp>,
    pub args: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for MethodCallStat {}

/// Pattern-match expression.
#[derive(Debug, Clone)]
pub struct MatchStat {
    pub match_id: Box<Exp>,
    pub match_val: Vec<Exp>,
    pub match_block: Vec<Vec<Exp>>,
    pub default_match_block: Vec<Exp>,
    pub pos: Option<Span>,
}
impl ExpNode for MatchStat {}

/// Inline native-code extension expression.
#[derive(Debug, Clone)]
pub struct ExtendStat {
    pub code: String,
    pub pos: Option<Span>,
}
impl ExpNode for ExtendStat {}

/// Exit expression.
#[derive(Debug, Clone)]
pub struct ExitStat {
    pub pos: Option<Span>,
}
impl ExpNode for ExitStat {}

/// Macro definition expression.
#[derive(Debug, Clone)]
pub struct MacroDefStat {
    pub match_pats: Vec<Vec<MacroPatItem>>,
    pub match_block: Vec<TokenTree>,
    pub pos: Option<Span>,
}
impl ExpNode for MacroDefStat {}

/// Union of all expression nodes.
///
/// Every language construct is represented here; there is deliberately no
/// separate statement node. A program is a sequence of expressions.
#[derive(Debug, Clone)]
pub enum Exp {
    // ------------------------------------------------------------------
    // Value-level expressions
    // ------------------------------------------------------------------
    Null(NullExp),
    True(TrueExp),
    False(FalseExp),
    VarArg(VarArgExp),
    Numeral(NumeralExp),
    Concat(ConcatExp),
    String(StringExp),
    List(ListExp),
    Map(MapExp),
    Unop(UnopExp),
    Binop(BinopExp),
    Binding(BindingExp),
    Annotation(AnnotationExp),
    Mapping(MappingExp),
    TypeExp(TypeExp),
    Id(IdExp),
    Parens(ParensExp),
    ObjectAccess(ObjectAccessExp),
    ListAccess(ListAccessExp),
    AttrAccess(AttrAccessExp),
    FuncCall(FuncCallExp),
    Lambda(LambdaExp),
    IfElse(IfElseExp),
    Names(NamesExp),
    MetaId(MetaIdExp),

    Print(PrintStat),
    Pass(PassStat),
    AssignStat(AssignStat),
    AssignBlock(AssignBlockStat),
    If(IfStat),
    For(ForStat),
    ForEach(ForEachStat),
    While(WhileStat),
    FunctionDef(FunctionDefStat),
    FuncTypeDef(FuncTypeDefStat),
    MethodDef(MethodDefStat),
    AttrDef(AttrDefStat),
    ClassDef(ClassDefStat),
    Import(ImportStat),
    Raise(RaiseStat),
    Try(TryStat),
    Global(GlobalStat),
    Break(BreakStat),
    Continue(ContinueStat),
    Type(TypeStat),
    Assert(AssertStat),
    Return(ReturnStat),
    Del(DelStat),
    Cmd(CmdStat),
    MethodCall(MethodCallStat),
    Match(MatchStat),
    Extend(ExtendStat),
    Exit(ExitStat),
    MacroDef(MacroDefStat),

    PatRep(Box<MacroMetaRepExpInPat>),
    BlockRep(Box<MacroMetaRepExpInBlock>),
}

impl ExpNode for Exp {}

impl Exp {
    /// Set the source span on this expression node.
    pub fn set_pos(&mut self, pos: Option<Span>) {
        match self {
            Exp::Null(e) => e.pos = pos,
            Exp::True(e) => e.pos = pos,
            Exp::False(e) => e.pos = pos,
            Exp::VarArg(e) => e.pos = pos,
            Exp::Numeral(e) => e.pos = pos,
            Exp::Concat(e) => e.pos = pos,
            Exp::String(e) => e.pos = pos,
            Exp::List(e) => e.pos = pos,
            Exp::Map(e) => e.pos = pos,
            Exp::Unop(e) => e.pos = pos,
            Exp::Binop(e) => e.pos = pos,
            Exp::Binding(e) => e.pos = pos,
            Exp::Annotation(e) => e.pos = pos,
            Exp::Mapping(e) => e.pos = pos,
            Exp::TypeExp(e) => e.pos = pos,
            Exp::Id(e) => e.pos = pos,
            Exp::Parens(e) => e.pos = pos,
            Exp::ObjectAccess(e) => e.pos = pos,
            Exp::ListAccess(e) => e.pos = pos,
            Exp::AttrAccess(e) => e.pos = pos,
            Exp::FuncCall(e) => e.pos = pos,
            Exp::Lambda(e) => e.pos = pos,
            Exp::IfElse(e) => e.pos = pos,
            Exp::Names(e) => e.pos = pos,
            Exp::MetaId(e) => e.pos = pos,
            Exp::Print(e) => e.pos = pos,
            Exp::Pass(e) => e.pos = pos,
            Exp::AssignStat(e) => e.pos = pos,
            Exp::AssignBlock(e) => e.pos = pos,
            Exp::If(e) => e.pos = pos,
            Exp::For(e) => e.pos = pos,
            Exp::ForEach(e) => e.pos = pos,
            Exp::While(e) => e.pos = pos,
            Exp::FunctionDef(e) => e.pos = pos,
            Exp::FuncTypeDef(e) => e.pos = pos,
            Exp::MethodDef(e) => e.pos = pos,
            Exp::AttrDef(e) => e.pos = pos,
            Exp::ClassDef(e) => e.pos = pos,
            Exp::Import(e) => e.pos = pos,
            Exp::Raise(e) => e.pos = pos,
            Exp::Try(e) => e.pos = pos,
            Exp::Global(e) => e.pos = pos,
            Exp::Break(e) => e.pos = pos,
            Exp::Continue(e) => e.pos = pos,
            Exp::Type(e) => e.pos = pos,
            Exp::Assert(e) => e.pos = pos,
            Exp::Return(e) => e.pos = pos,
            Exp::Del(e) => e.pos = pos,
            Exp::Cmd(e) => e.pos = pos,
            Exp::MethodCall(e) => e.pos = pos,
            Exp::Match(e) => e.pos = pos,
            Exp::Extend(e) => e.pos = pos,
            Exp::Exit(e) => e.pos = pos,
            Exp::MacroDef(e) => e.pos = pos,
            Exp::PatRep(_) | Exp::BlockRep(_) => {
                // Macro-related nodes carry token positions internally.
            }
        }
    }

    /// Borrow the source span of this expression, if it has one.
    pub fn pos(&self) -> Option<&Span> {
        match self {
            Exp::Null(e) => e.pos.as_ref(),
            Exp::True(e) => e.pos.as_ref(),
            Exp::False(e) => e.pos.as_ref(),
            Exp::VarArg(e) => e.pos.as_ref(),
            Exp::Numeral(e) => e.pos.as_ref(),
            Exp::Concat(e) => e.pos.as_ref(),
            Exp::String(e) => e.pos.as_ref(),
            Exp::List(e) => e.pos.as_ref(),
            Exp::Map(e) => e.pos.as_ref(),
            Exp::Unop(e) => e.pos.as_ref(),
            Exp::Binop(e) => e.pos.as_ref(),
            Exp::Binding(e) => e.pos.as_ref(),
            Exp::Annotation(e) => e.pos.as_ref(),
            Exp::Mapping(e) => e.pos.as_ref(),
            Exp::TypeExp(e) => e.pos.as_ref(),
            Exp::Id(e) => e.pos.as_ref(),
            Exp::Parens(e) => e.pos.as_ref(),
            Exp::ObjectAccess(e) => e.pos.as_ref(),
            Exp::ListAccess(e) => e.pos.as_ref(),
            Exp::AttrAccess(e) => e.pos.as_ref(),
            Exp::FuncCall(e) => e.pos.as_ref(),
            Exp::Lambda(e) => e.pos.as_ref(),
            Exp::IfElse(e) => e.pos.as_ref(),
            Exp::Names(e) => e.pos.as_ref(),
            Exp::MetaId(e) => e.pos.as_ref(),
            Exp::Print(e) => e.pos.as_ref(),
            Exp::Pass(e) => e.pos.as_ref(),
            Exp::AssignStat(e) => e.pos.as_ref(),
            Exp::AssignBlock(e) => e.pos.as_ref(),
            Exp::If(e) => e.pos.as_ref(),
            Exp::For(e) => e.pos.as_ref(),
            Exp::ForEach(e) => e.pos.as_ref(),
            Exp::While(e) => e.pos.as_ref(),
            Exp::FunctionDef(e) => e.pos.as_ref(),
            Exp::FuncTypeDef(e) => e.pos.as_ref(),
            Exp::MethodDef(e) => e.pos.as_ref(),
            Exp::AttrDef(e) => e.pos.as_ref(),
            Exp::ClassDef(e) => e.pos.as_ref(),
            Exp::Import(e) => e.pos.as_ref(),
            Exp::Raise(e) => e.pos.as_ref(),
            Exp::Try(e) => e.pos.as_ref(),
            Exp::Global(e) => e.pos.as_ref(),
            Exp::Break(e) => e.pos.as_ref(),
            Exp::Continue(e) => e.pos.as_ref(),
            Exp::Type(e) => e.pos.as_ref(),
            Exp::Assert(e) => e.pos.as_ref(),
            Exp::Return(e) => e.pos.as_ref(),
            Exp::Del(e) => e.pos.as_ref(),
            Exp::Cmd(e) => e.pos.as_ref(),
            Exp::MethodCall(e) => e.pos.as_ref(),
            Exp::Match(e) => e.pos.as_ref(),
            Exp::Extend(e) => e.pos.as_ref(),
            Exp::Exit(e) => e.pos.as_ref(),
            Exp::MacroDef(e) => e.pos.as_ref(),
            Exp::PatRep(_) | Exp::BlockRep(_) => None,
        }
    }
}

// =============================================================================
// Macro nodes
// =============================================================================

/// Meta id inside macro *patterns* (input side), e.g. `$v: str`.
#[derive(Debug, Clone)]
pub struct MacroMetaId {
    pub id: Exp,
    pub frag_spec: Exp,
}

/// A single item that can appear inside a macro pattern's repetition group.
#[derive(Debug, Clone)]
pub enum MacroPatItem {
    Token(Token),
    MetaVar(MacroMetaId),
    MetaId(MetaIdExp),
    Rep(Box<MacroMetaRepExpInPat>),
    Tree(TokenTree),
}

/// Meta expression inside macro *patterns* (input), e.g. `$(...)+`.
#[derive(Debug, Clone)]
pub struct MacroMetaRepExpInPat {
    pub token_trees: Vec<MacroPatItem>,
    pub rep_sep: Option<Token>,
    pub rep_op: String,
}

/// A single item that can appear inside a macro body's token tree.
#[derive(Debug, Clone)]
pub enum MacroBodyItem {
    Token(Token),
    MetaId(MetaIdExp),
    Rep(Box<MacroMetaRepExpInBlock>),
    Tree(TokenTree),
}

/// Meta expression inside macro *blocks* (output), e.g. `${...}+`.
#[derive(Debug, Clone)]
pub struct MacroMetaRepExpInBlock {
    pub token_trees: TokenTree,
    pub rep_sep: Option<Exp>,
    pub rep_op: Option<Exp>,
}

/// A child element of a [`TokenTree`].
#[derive(Debug, Clone)]
pub enum TokenTreeChild {
    Token(Token),
    MetaId(MetaIdExp),
    MacroCall(CallMacro),
    PatRep(Box<MacroMetaRepExpInPat>),
    BlockRep(Box<MacroMetaRepExpInBlock>),
    Tree(TokenTree),
}

/// A balanced delimited group of tokens used by the macro system.
#[derive(Debug, Clone)]
pub struct TokenTree {
    pub child: Vec<TokenTreeChild>,
    pub open_ch: Token,
    pub close_ch: Token,
}

/// A macro invocation.
#[derive(Debug, Clone)]
pub struct CallMacro {
    pub name: String,
    pub token_trees: Vec<TokenTreeChild>,
}

/// Top-level AST union.
#[derive(Debug, Clone)]
pub enum Ast {
    Exp(Exp),
    TokenTree(TokenTree),
}

//! Statement-style expression parser.
//!
//! There is no separate statement AST: every construct is parsed into an
//! [`Exp`]. This module only contains the keyword-led and suffix-led forms
//! that look like traditional statements, plus the small `parse`/`parse_stats`
//! entry points kept for existing callers.

use crate::ast::{
    AssertStat, AssignBlockStat, AssignStat, AttrDefStat, BreakStat, ClassDefStat, CmdStat,
    ContinueStat, DelStat, ExitStat, Exp, ForEachStat, ForStat, FuncCallExp, FunctionDefStat,
    GlobalStat, IdExp, IfStat, ImportStat, MacroDefStat, MatchStat, MethodCallStat, MethodDefStat,
    PassStat, PrintStat, RaiseStat, ReturnStat, TryStat, TypeStat, UnopExp, WhileStat,
};
use crate::lexer::keywords::*;
use crate::lexer::token::{Pos, Token, TokenType};
use crate::macros::Macro;
use crate::parser::exp::ExpParser;
use crate::parser::macro_body::MacroBodyParser;
use crate::parser::macro_pat::MacroPatParser;
use crate::parser::names::NamesParser;
use crate::parser::{ParseError, Parser};

pub struct StatParser;

impl StatParser {
    /// Parse a variable list for assignments.
    pub fn parse_var_list(parser: &mut Parser) -> Result<Vec<Exp>, ParseError> {
        let exp = ExpParser::parse_prefixexp(parser)?;
        let mut var_list = vec![Self::check_var(parser, exp)?];
        while parser.match_kind(TokenType::SepComma) {
            parser.skip();
            let exp = ExpParser::parse_prefixexp(parser)?;
            var_list.push(Self::check_var(parser, exp)?);
        }
        Ok(var_list)
    }

    fn check_var(parser: &mut Parser, exp: Exp) -> Result<Exp, ParseError> {
        match exp {
            Exp::Id(_)
            | Exp::ObjectAccess(_)
            | Exp::ListAccess(_)
            | Exp::Mapping(_)
            | Exp::Annotation(_) => Ok(exp),
            _ => Err(ParseError::syntax(
                parser.peek_token().unwrap_or(&Token {
                    pos: Pos::simple(0, 0),
                    typ: TokenType::EOF,
                    value: "EOF".into(),
                }),
                parser.file_path,
                "Expected a variable in assignment target",
                "變數必須係 identifier、屬性訪問、下標訪問或映射",
            )),
        }
    }

    /// Entry point for parsing a single expression (statement position).
    pub fn parse(parser: &mut Parser) -> Result<Option<Exp>, ParseError> {
        if parser.is_eof() {
            return Ok(Some(Exp::Exit(ExitStat { pos: None })));
        }
        let start = parser.cur_pos();
        let mut exp = ExpParser::parse_exp(parser)?;
        exp = Self::finish_exp_suffix(parser, exp)?;
        let end = parser.last_pos();
        exp.set_pos(Some(start.span_to(end)));
        Ok(Some(exp))
    }

    /// Parse expressions until EOF, returning a vector.
    pub fn parse_stats(parser: &mut Parser) -> Result<Vec<Exp>, ParseError> {
        let mut stats = Vec::new();
        loop {
            if parser.is_eof() {
                break;
            }
            match Self::parse(parser)? {
                Some(stat) => stats.push(stat),
                None => break,
            }
        }
        Ok(stats)
    }

    /// Dispatch keyword-led constructs that used to be statements.
    ///
    /// Returns `Ok(None)` without consuming any token when the current token
    /// does not start such a construct.
    pub fn try_parse_keyword_exp(parser: &mut Parser) -> Result<Option<Exp>, ParseError> {
        if parser.peek_type() != Some(TokenType::Keyword) {
            return Ok(None);
        }
        let value = match parser.peek_value() {
            Some(v) => v.to_string(),
            None => return Ok(None),
        };
        let exp = match value.as_str() {
            KW_PRINT => {
                parser.skip();
                Self::parse_print_stat(parser)?
            }
            KW_EXIT | KW_EXIT_1 | KW_EXIT_2 => {
                parser.skip();
                Self::parse_exit_stat(parser)?
            }
            KW_ASSIGN => {
                parser.skip();
                Self::parse_assign_stat(parser)?
            }
            KW_IF => {
                parser.skip();
                Self::parse_if_stat(parser)?
            }
            KW_IMPORT => {
                parser.skip();
                Self::parse_import_stat(parser)?
            }
            KW_GLOBAL_SET => {
                parser.skip();
                Self::parse_global_stat(parser)?
            }
            KW_BREAK => {
                parser.skip();
                Self::parse_break_stat(parser)?
            }
            KW_CONTINUE => {
                parser.skip();
                Self::parse_continue_stat(parser)?
            }
            KW_WHILE_DO => {
                parser.skip();
                Self::parse_while_stat(parser)?
            }
            KW_PASS => {
                parser.skip();
                Self::parse_pass_stat(parser)?
            }
            KW_RETURN => {
                parser.skip();
                Self::parse_return_stat(parser)?
            }
            KW_DEL | KW_DEL2 => {
                parser.skip();
                Self::parse_del_stat(parser)?
            }
            KW_TYPE => {
                parser.skip();
                Self::parse_type_stat(parser)?
            }
            KW_ASSERT => {
                parser.skip();
                Self::parse_assert_stat(parser)?
            }
            KW_TRY => {
                parser.skip();
                Self::parse_try_stat(parser)?
            }
            KW_RAISE => {
                parser.skip();
                Self::parse_raise_stat(parser)?
            }
            KW_CMD => {
                parser.skip();
                Self::parse_cmd_stat(parser)?
            }
            KW_STACKINIT => {
                parser.skip();
                Self::parse_stack_init_stat(parser)?
            }
            KW_PUSH => {
                parser.skip();
                Self::parse_stack_push_stat(parser)?
            }
            KW_POP => {
                parser.skip();
                Self::parse_stack_pop_stat(parser)?
            }
            KW_MATCH => {
                parser.skip();
                Self::parse_match_stat(parser)?
            }
            "&&" => {
                parser.skip();
                Self::parse_for_each_stat(parser)?
            }
            KW_PLS => {
                parser.skip();
                Self::parse_pls_stat(parser)?
            }
            _ => return Ok(None),
        };
        Ok(Some(exp))
    }

    pub fn finish_exp_suffix(parser: &mut Parser, prefix_exp: Exp) -> Result<Exp, ParseError> {
        match parser.peek_value() {
            Some(v) if v == KW_FROM => Self::parse_for_stat(parser, prefix_exp),
            Some(v) if v == KW_GET_VALUE => Self::parse_suffix_assign_stat(parser, prefix_exp),
            Some(v) if v == KW_LST_ASSIGN => Self::parse_list_assign_stat(parser, prefix_exp),
            Some(v) if v == KW_SET_ASSIGN => Self::parse_set_assign_stat(parser, prefix_exp),
            Some(v) if v == KW_LAA1 || v == KW_GAMLAA1 => {
                Self::parse_class_method_call_stat(parser, prefix_exp)
            }
            _ => Ok(prefix_exp),
        }
    }

    // -------------------------------------------------------------------------
    // Individual statement-style expression parsers
    // -------------------------------------------------------------------------

    fn parse_print_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let args = ExpParser::parse_args(parser)?;
        parser.eat_value(KW_ENDPRINT)?;
        Ok(Exp::Print(PrintStat { args, pos: None }))
    }

    fn parse_exit_stat(_parser: &mut Parser) -> Result<Exp, ParseError> {
        Ok(Exp::Exit(ExitStat { pos: None }))
    }

    /// Parser for multi-assign block: `介紹返 => ... 先啦`.
    fn parse_assign_block(parser: &mut Parser) -> Result<Exp, ParseError> {
        if parser.match_value(KW_END_ASSIGN) {
            parser.skip();
            return Ok(Exp::Pass(PassStat { pos: None }));
        }
        let mut var_list = Vec::new();
        let mut exp_list = Vec::new();
        while !parser.match_value(KW_END_ASSIGN) {
            var_list.push(Self::parse_var_list(parser)?.into_iter().next().unwrap());
            parser.eat_value(KW_IS)?;
            exp_list.push(
                ExpParser::parse_exp_list(parser)?
                    .into_iter()
                    .next()
                    .unwrap(),
            );
        }
        parser.eat_value(KW_END_ASSIGN)?;
        Ok(Exp::AssignBlock(AssignBlockStat {
            var_list,
            exp_list,
            pos: None,
        }))
    }

    fn parse_assign_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let type_params = ExpParser::parse_type_params(parser)?;
        match parser.peek_value() {
            Some(v) if v == KW_DO => {
                if !type_params.is_empty() {
                    return Err(Self::type_params_unsupported(parser));
                }
                parser.skip();
                Self::parse_assign_block(parser)
            }
            Some(v) if v == KW_FUNCTION => {
                parser.skip();
                Self::parse_func_def_stat(parser, type_params)
            }
            _ => {
                let var_list = Self::parse_var_list(parser)?;
                parser.eat_value(KW_IS)?;
                match parser.peek_value() {
                    Some(v) if v == KW_CLASS_DEF => {
                        parser.skip();
                        Self::parse_class_def(
                            parser,
                            var_list.into_iter().next().unwrap(),
                            type_params,
                        )
                    }
                    Some(v) if v == KW_MACRO_DEF => {
                        if !type_params.is_empty() {
                            return Err(Self::type_params_unsupported(parser));
                        }
                        parser.skip();
                        Self::parse_macro_def(parser, var_list.into_iter().next().unwrap())
                    }
                    _ => {
                        if !type_params.is_empty() {
                            return Err(Self::type_params_unsupported(parser));
                        }
                        let exp_list = ExpParser::parse_exp_list(parser)?;
                        Ok(Exp::AssignStat(AssignStat {
                            var_list,
                            exp_list,
                            pos: None,
                        }))
                    }
                }
            }
        }
    }

    fn type_params_unsupported(parser: &Parser) -> ParseError {
        ParseError::syntax(
            parser.peek_token().unwrap_or(&Token {
                pos: Pos::simple(0, 0),
                typ: TokenType::EOF,
                value: "EOF".into(),
            }),
            parser.file_path,
            "类型参数只能用于函数或类定义",
            "例如 `介紹返 [T] @foo ...` 或 `介紹返 [T] foo 係 乜X { ... }`",
        )
    }

    fn parse_if_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let mut elif_exps = Vec::new();
        let mut elif_blocks = Vec::new();
        let mut else_blocks = Vec::new();

        let if_exp = ExpParser::parse_exp(parser)?;
        parser.eat_values(&[KW_THEN, KW_DO, "{"])?;

        let if_blocks = parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_kind(TokenType::SepRCurly),
        )?;
        parser.eat_kind(TokenType::SepRCurly)?;

        while parser.match_value(KW_ELIF) {
            parser.eat_value(KW_ELIF)?;
            elif_exps.push(ExpParser::parse_exp(parser)?);
            parser.eat_values(&[KW_THEN, KW_DO, "{"])?;
            let elif_block = parser.many(
                |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                |p| p.match_kind(TokenType::SepRCurly),
            )?;
            parser.eat_kind(TokenType::SepRCurly)?;
            elif_blocks.push(elif_block);
        }

        if parser.match_value(KW_ELSE_OR_NOT) {
            parser.eat_values(&[KW_ELSE_OR_NOT, KW_THEN, KW_DO, "{"])?;
            else_blocks = vec![parser.many(
                |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                |p| p.match_kind(TokenType::SepRCurly),
            )?];
            parser.eat_kind(TokenType::SepRCurly)?;
        }

        Ok(Exp::If(IfStat {
            if_exp: Box::new(if_exp),
            if_block: if_blocks,
            elif_exps,
            elif_blocks,
            else_blocks,
            pos: None,
        }))
    }

    fn parse_import_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let names = NamesParser::parse(parser)?;
        Ok(Exp::Import(ImportStat {
            names: Box::new(names),
            pos: None,
        }))
    }

    fn parse_global_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let idlist = ExpParser::parse_idlist(parser)?.unwrap_or_default();
        Ok(Exp::Global(GlobalStat { idlist, pos: None }))
    }

    fn parse_break_stat(_parser: &mut Parser) -> Result<Exp, ParseError> {
        Ok(Exp::Break(BreakStat { pos: None }))
    }

    fn parse_continue_stat(_parser: &mut Parser) -> Result<Exp, ParseError> {
        Ok(Exp::Continue(ContinueStat { pos: None }))
    }

    fn parse_while_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let blocks = parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_value(KW_WHILE),
        )?;
        parser.eat_value(KW_WHILE)?;
        let cond_exp = ExpParser::parse_exp(parser)?;
        parser.eat_value(KW_WHI_END)?;
        Ok(Exp::While(WhileStat {
            cond_exp: Box::new(Exp::Unop(UnopExp {
                op: "not".into(),
                exp: Box::new(cond_exp),
                pos: None,
            })),
            blocks,
            pos: None,
        }))
    }

    fn parse_pass_stat(_parser: &mut Parser) -> Result<Exp, ParseError> {
        Ok(Exp::Pass(PassStat { pos: None }))
    }

    fn parse_return_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let exps = ExpParser::parse_exp_list(parser)?;
        Ok(Exp::Return(ReturnStat { exps, pos: None }))
    }

    fn parse_del_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let exps = ExpParser::parse_exp_list(parser)?;
        Ok(Exp::Del(DelStat { exps, pos: None }))
    }

    fn parse_type_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let exps = vec![ExpParser::parse_exp(parser)?];
        Ok(Exp::Type(TypeStat { exps, pos: None }))
    }

    fn parse_assert_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let exps = ExpParser::parse_exp(parser)?;
        Ok(Exp::Assert(AssertStat {
            exps: Box::new(exps),
            pos: None,
        }))
    }

    fn parse_try_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        parser.eat_value(KW_DO)?;
        parser.eat_kind(TokenType::SepLCurly)?;

        let try_blocks = parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_kind(TokenType::SepRCurly),
        )?;
        parser.eat_kind(TokenType::SepRCurly)?;
        parser.eat_value(KW_EXCEPT)?;

        let mut except_exps = vec![ExpParser::parse_exp(parser)?];
        parser.eat_value(KW_THEN)?;
        parser.eat_value(KW_DO)?;
        parser.eat_kind(TokenType::SepLCurly)?;
        let mut except_blocks = vec![parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_kind(TokenType::SepRCurly),
        )?];
        parser.eat_kind(TokenType::SepRCurly)?;

        while parser.match_value(KW_EXCEPT) {
            parser.skip();
            parser.eat_value(KW_THEN)?;
            except_exps.push(ExpParser::parse_exp(parser)?);
            parser.eat_value(KW_DO)?;
            parser.eat_kind(TokenType::SepLCurly)?;
            except_blocks.push(parser.many(
                |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                |p| p.match_kind(TokenType::SepRCurly),
            )?);
            parser.eat_kind(TokenType::SepRCurly)?;
        }

        let finally_blocks = if parser.match_value(KW_FINALLY) {
            parser.skip();
            parser.eat_value(KW_DO)?;
            parser.eat_kind(TokenType::SepLCurly)?;
            let blocks = parser.many(
                |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                |p| p.match_kind(TokenType::SepRCurly),
            )?;
            parser.eat_kind(TokenType::SepRCurly)?;
            blocks
        } else {
            Vec::new()
        };

        Ok(Exp::Try(TryStat {
            try_blocks,
            except_exps,
            except_blocks,
            finally_blocks,
            pos: None,
        }))
    }

    fn parse_raise_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let name_exp = ExpParser::parse_exp(parser)?;
        parser.eat_value(KW_RAISE_END)?;
        Ok(Exp::Raise(RaiseStat {
            name_exp: Box::new(name_exp),
            pos: None,
        }))
    }

    fn parse_cmd_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let args = ExpParser::parse_args(parser)?;
        Ok(Exp::Cmd(CmdStat { args, pos: None }))
    }

    fn parse_for_stat(parser: &mut Parser, id: Exp) -> Result<Exp, ParseError> {
        parser.eat_value(KW_FROM)?;
        let from_exp = ExpParser::parse_exp(parser)?;
        parser.eat_value(KW_TO)?;
        let to_exp = ExpParser::parse_exp(parser)?;
        let blocks = parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_value(KW_ENDFOR),
        )?;
        parser.eat_value(KW_ENDFOR)?;
        Ok(Exp::For(ForStat {
            var: Box::new(id),
            from_exp: Box::new(from_exp),
            to_exp: Box::new(to_exp),
            blocks,
            pos: None,
        }))
    }

    fn parse_func_def_stat(parser: &mut Parser, type_params: Vec<Exp>) -> Result<Exp, ParseError> {
        let name_tk = parser.eat_kind(TokenType::Identifier)?;
        let args = ExpParser::parse_idlist(parser)?.unwrap_or_default();
        parser.eat_value(KW_FUNC_BEGIN)?;

        let return_type = if parser.match_value(KW_DOT) {
            parser.skip();
            Some(Box::new(ExpParser::parse_type_id(parser)?))
        } else {
            None
        };
        let blocks = parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_value(KW_FUNC_END),
        )?;
        parser.eat_value(KW_FUNC_END)?;
        Ok(Exp::FunctionDef(FunctionDefStat {
            name_exp: Box::new(Exp::Id(IdExp {
                name: name_tk.value,
                pos: None,
            })),
            type_params,
            args,
            blocks,
            return_type,
            pos: None,
        }))
    }

    fn parse_suffix_assign_stat(parser: &mut Parser, prefix_exp: Exp) -> Result<Exp, ParseError> {
        parser.skip();
        let var_list = Self::parse_var_list(parser)?;
        Ok(Exp::AssignStat(AssignStat {
            var_list,
            exp_list: vec![prefix_exp],
            pos: None,
        }))
    }

    fn parse_class_method_call_stat(
        parser: &mut Parser,
        prefix_exp: Exp,
    ) -> Result<Exp, ParseError> {
        parser.eat_any_value(&[KW_LAA1, KW_GAMLAA1])?;
        Ok(prefix_exp)
    }

    fn parse_list_assign_stat(parser: &mut Parser, prefix_exp: Exp) -> Result<Exp, ParseError> {
        parser.eat_value(KW_LST_ASSIGN)?;
        parser.eat_value(KW_DO)?;
        let varlist = Self::parse_var_list(parser)?;
        Ok(Exp::AssignStat(AssignStat {
            var_list: varlist,
            exp_list: vec![prefix_exp],
            pos: None,
        }))
    }

    fn parse_set_assign_stat(parser: &mut Parser, prefix_exp: Exp) -> Result<Exp, ParseError> {
        parser.eat_value(KW_SET_ASSIGN)?;
        parser.eat_value(KW_DO)?;
        let varlist = Self::parse_var_list(parser)?;
        Ok(Exp::AssignStat(AssignStat {
            var_list: varlist,
            exp_list: vec![prefix_exp],
            pos: None,
        }))
    }

    fn parse_stack_init_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let exps = ExpParser::parse_exp(parser)?;
        Ok(Exp::AssignStat(AssignStat {
            var_list: vec![exps.clone()],
            exp_list: vec![Exp::FuncCall(FuncCallExp {
                prefix_exp: Box::new(Exp::Id(IdExp {
                    name: "stack".into(),
                    pos: None,
                })),
                args: Vec::new(),
                pos: None,
            })],
            pos: None,
        }))
    }

    fn parse_stack_push_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        parser.eat_value(KW_DO)?;
        let exps = ExpParser::parse_exp(parser)?;
        let args = ExpParser::parse_args(parser)?;
        Ok(Exp::MethodCall(MethodCallStat {
            name_exp: Box::new(exps),
            method: Box::new(Exp::Id(IdExp {
                name: "push".into(),
                pos: None,
            })),
            args,
            pos: None,
        }))
    }

    fn parse_stack_pop_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        parser.eat_value(KW_DO)?;
        let exps = ExpParser::parse_exp(parser)?;
        Ok(Exp::MethodCall(MethodCallStat {
            name_exp: Box::new(exps),
            method: Box::new(Exp::Id(IdExp {
                name: "pop".into(),
                pos: None,
            })),
            args: Vec::new(),
            pos: None,
        }))
    }

    fn parse_match_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let mut match_val = Vec::new();
        let mut match_block = Vec::new();
        let mut default_match_block = Vec::new();
        let match_id = ExpParser::parse_exp(parser)?;

        parser.eat_value(KW_DO)?;

        while !parser.match_value(KW_FUNC_END) {
            while parser.match_value("|") {
                parser.skip();
                if parser.match_value(KW_CASE) {
                    parser.skip();
                    match_val.push(ExpParser::parse_exp(parser)?);
                    parser.eat_value(KW_DO)?;
                    parser.eat_kind(TokenType::SepLCurly)?;
                    let block = parser.many(
                        |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                        |p| p.match_kind(TokenType::SepRCurly),
                    )?;
                    parser.eat_kind(TokenType::SepRCurly)?;
                    match_block.push(block);
                } else if parser.match_value("_") {
                    parser.skip();
                    parser.eat_value(KW_DO)?;
                    parser.eat_kind(TokenType::SepLCurly)?;
                    default_match_block = parser.many(
                        |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                        |p| p.match_kind(TokenType::SepRCurly),
                    )?;
                    parser.eat_kind(TokenType::SepRCurly)?;
                } else {
                    return Err(ParseError::syntax(
                        parser.peek_token().unwrap_or(&Token {
                            pos: Pos::simple(0, 0),
                            typ: TokenType::EOF,
                            value: "EOF".into(),
                        }),
                        parser.file_path,
                        "MatchBlock只允許`撞見`同`_`",
                        "用 `撞見` 指定 case，或用 `_` 作默認",
                    ));
                }
            }
        }

        parser.eat_value(KW_FUNC_END)?;
        Ok(Exp::Match(MatchStat {
            match_id: Box::new(match_id),
            match_val,
            match_block,
            default_match_block,
            pos: None,
        }))
    }

    fn parse_for_each_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let id_list = ExpParser::parse_idlist(parser)?.unwrap_or_default();
        parser.eat_value(KW_IN)?;
        let exp_list = ExpParser::parse_exp_list(parser)?;
        parser.eat_value(KW_DO)?;
        parser.eat_kind(TokenType::SepLCurly)?;
        let blocks = parser.many(
            |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
            |p| p.match_kind(TokenType::SepRCurly),
        )?;
        parser.eat_kind(TokenType::SepRCurly)?;
        Ok(Exp::ForEach(ForEachStat {
            id_list,
            exp_list,
            blocks,
            pos: None,
        }))
    }

    fn parse_pls_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        let func_name = ExpParser::parse_exp(parser)?;
        parser.eat_value(KW_LAA1)?;
        Ok(Exp::FuncCall(FuncCallExp {
            prefix_exp: Box::new(func_name),
            args: Vec::new(),
            pos: None,
        }))
    }

    fn parse_class_def(
        parser: &mut Parser,
        class_name: Exp,
        type_params: Vec<Exp>,
    ) -> Result<Exp, ParseError> {
        parser.eat_kind(TokenType::SepLCurly)?;
        let class_extend = if parser.match_value(KW_EXTEND) {
            parser.skip();
            ExpParser::parse_exp_list(parser)?
        } else {
            Vec::new()
        };
        let class_blocks = parser.many(
            |p| Self::parse_class_block(p),
            |p| p.match_kind(TokenType::SepRCurly),
        )?;
        parser.eat_kind(TokenType::SepRCurly)?;
        Ok(Exp::ClassDef(ClassDefStat {
            class_name: Box::new(class_name),
            type_params,
            class_extend,
            class_blocks,
            pos: None,
        }))
    }

    fn parse_class_block(parser: &mut Parser) -> Result<Exp, ParseError> {
        match parser.peek_value() {
            Some(v) if v == KW_METHOD => {
                parser.skip();
                let name_exp = ExpParser::parse_exp(parser)?;
                let args = ExpParser::parse_idlist(parser)?.unwrap_or_default();
                parser.eat_value(KW_DO)?;
                parser.eat_kind(TokenType::SepLCurly)?;
                let blocks = parser.many(
                    |p| Self::parse(p).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
                    |p| p.match_kind(TokenType::SepRCurly),
                )?;
                parser.eat_kind(TokenType::SepRCurly)?;
                Ok(Exp::MethodDef(MethodDefStat {
                    name_exp: Box::new(name_exp),
                    args,
                    class_blocks: blocks,
                    pos: None,
                }))
            }
            Some(v) if v == KW_CLASS_ASSIGN => {
                parser.skip();
                Self::parse_class_assign_stat(parser)
            }
            Some(v) if v == KW_CLASS_INIT => {
                parser.skip();
                parser.eat_value(KW_DO)?;
                parser.eat_kind(TokenType::SepLCurly)?;
                let attrs = ExpParser::parse_attrs_def(parser)?;
                parser.eat_kind(TokenType::SepRCurly)?;
                Ok(Exp::AttrDef(AttrDefStat {
                    attrs_list: attrs,
                    pos: None,
                }))
            }
            _ => Self::parse(parser).map(|s| s.unwrap_or(Exp::Pass(PassStat { pos: None }))),
        }
    }

    fn parse_class_assign_stat(parser: &mut Parser) -> Result<Exp, ParseError> {
        Err(ParseError::syntax(
            parser.peek_token().unwrap_or(&Token {
                pos: Pos::simple(0, 0),
                typ: TokenType::EOF,
                value: "EOF".into(),
            }),
            parser.file_path,
            "`parse_class_assign_stat` is not defined in the Python source",
            "please implement class assignment parsing",
        ))
    }

    fn parse_macro_def(parser: &mut Parser, macro_name: Exp) -> Result<Exp, ParseError> {
        let name = match macro_name {
            Exp::Id(IdExp { name, .. }) => name,
            _ => {
                return Err(ParseError::syntax(
                    parser.peek_token().unwrap_or(&Token {
                        pos: Pos::simple(0, 0),
                        typ: TokenType::EOF,
                        value: "EOF".into(),
                    }),
                    parser.file_path,
                    "Macro 名必須係 identifier",
                    "例如 `介紹返 foo 係 袋仔的法寶`",
                ));
            }
        };

        parser.eat_value(KW_DO)?;
        let mut match_rules: Vec<Vec<crate::ast::MacroPatItem>> = Vec::new();
        let mut match_blocks = Vec::new();

        while !parser.match_value(KW_FUNC_END) {
            while parser.match_value("|") {
                parser.skip();
                parser.eat_kind(TokenType::SepLParen)?;
                let cur_match_rules = parser.many(
                    |p| MacroPatParser::parse_macro_rule(p),
                    |p| p.match_kind(TokenType::SepRParen),
                )?;
                parser.eat_kind(TokenType::SepRParen)?;
                match_rules.push(cur_match_rules);
                parser.eat_value(KW_DO)?;
                let body = MacroBodyParser::parse_tokentrees(parser)?;
                match_blocks.push(body);
            }
        }

        parser.eat_value(KW_FUNC_END)?;

        // Register the macro so subsequent macro calls can expand it.
        parser.macro_registry.borrow_mut().register(
            name.clone(),
            Macro {
                name: name.clone(),
                patterns: match_rules.clone(),
                bodies: match_blocks.clone(),
            },
        );

        Ok(Exp::MacroDef(MacroDefStat {
            match_pats: match_rules,
            match_block: match_blocks,
            pos: None,
        }))
    }
}

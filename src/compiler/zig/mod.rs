mod modules;
mod utils;

use std::collections::{HashMap, HashSet};

use crate::ast::{
    AnnotationExp, AssignBlockStat, AssignExp, AssignStat, AttrDefStat, BinopExp, ClassDefStat,
    ConcatExp, Exp, FalseExp, ForEachStat, ForStat, FuncCallExp, FunctionDefStat, IdExp, IfElseExp,
    IfStat, ListAccessExp, ListExp, MapExp, MappingExp, MethodDefStat, NamesExp, NullExp,
    NumeralExp, ObjectAccessExp, ParensExp, PrintStat, ReturnStat, StringExp, TrueExp, TypeStat,
    UnopExp, WhileStat,
};
use crate::lexer::Lexer;
use crate::lexer::span::Span;
use crate::parser::{Parser as CanParser, StatParser};

use super::{CodegenError, LineMap};
use utils::zig_escape_string;

pub const RUNTIME_DIR: include_dir::Dir<'static> =
    include_dir::include_dir!("$CARGO_MANIFEST_DIR/runtime");

/// Zig code generator.
pub struct ZigCodegen {
    tab: String,
    line: usize,
    code: String,
    line_mmap: LineMap,
    id_map: HashMap<String, String>,
    next_id: usize,
    functions: HashMap<String, String>,
    classes: HashMap<String, String>,
    methods: HashMap<String, String>,
    function_depth: usize,
    temp_id: usize,
    /// Names that resolve to Zig locals in the callable currently being generated.  
    /// Anything else is looked up in the runtime environment.
    locals: HashSet<String>,
}

impl Default for ZigCodegen {
    fn default() -> Self {
        Self::new()
    }
}

impl ZigCodegen {
    pub fn new() -> Self {
        Self {
            tab: String::new(),
            line: 1,
            code: String::new(),
            line_mmap: HashMap::new(),
            id_map: HashMap::new(),
            next_id: 0,
            functions: HashMap::new(),
            classes: HashMap::new(),
            methods: HashMap::new(),
            function_depth: 0,
            temp_id: 0,
            locals: HashSet::new(),
        }
    }

    /// Consume the generator and return the generated Zig code and line map.
    pub fn into_code_and_line_map(self) -> (String, LineMap) {
        (self.code, self.line_mmap)
    }

    fn ident(&mut self, name: &str) -> String {
        if let Some(id) = self.id_map.get(name) {
            return id.clone();
        }
        let id = format!("v{}", self.next_id);
        self.next_id += 1;
        self.id_map.insert(name.to_string(), id.clone());
        id
    }

    fn fresh_temp(&mut self, prefix: &str) -> String {
        let id = format!("__{}_{}", prefix, self.temp_id);
        self.temp_id += 1;
        id
    }

    fn push_raw(&mut self, text: &str) {
        self.line += text.bytes().filter(|&b| b == b'\n').count();
        self.code.push_str(text);
    }

    fn emit_line(&mut self, text: &str, span: Option<&Span>) {
        let start = self.line;
        let line = format!("{}{}\n", self.tab, text);
        self.line += 1;
        self.code.push_str(&line);
        if let Some(span) = span {
            for c_line in start..self.line {
                let entry = self.line_mmap.entry(c_line).or_default();
                for can_line in span.start.line..=span.end.line {
                    if !entry.contains(&can_line) {
                        entry.push(can_line);
                    }
                }
            }
        }
    }

    fn emit_stat(&mut self, text: &str, stat: &Exp) {
        self.emit_line(text, stat.pos());
    }

    /// Generate a complete Zig translation unit.
    pub fn codegen_program(&mut self, stats: &[Exp]) -> Result<String, CodegenError> {
        let mut functions: Vec<&FunctionDefStat> = Vec::new();
        for stat in stats {
            if let Exp::FunctionDef(function) = stat {
                let name = match &*function.name_exp {
                    Exp::Id(IdExp { name, .. }) => name.clone(),
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "function name must be an identifier".to_string(),
                        ));
                    }
                };
                let id = self.ident(&name);
                let zig_name = format!("cantonese_fn_{}", id);
                self.functions.insert(name, zig_name);
                functions.push(function);
            }
        }

        let mut classes: Vec<&ClassDefStat> = Vec::new();
        let mut method_definitions: Vec<(String, &MethodDefStat)> = Vec::new();
        for stat in stats {
            if let Exp::ClassDef(class) = stat {
                let class_name = class_name(class)?;
                let class_id = self.ident(&class_name);
                self.classes.insert(class_name.clone(), class_id.clone());
                classes.push(class);

                for block in &class.class_blocks {
                    if let Exp::MethodDef(method) = block {
                        let method_name = method_name(method)?;
                        let key = format!("{}::{}", class_name, method_name);
                        let zig_name = format!("cantonese_method_{}", self.fresh_temp("method"));
                        self.methods.insert(key, zig_name.clone());
                        method_definitions.push((zig_name, method));
                    }
                }
            }
        }

        self.push_raw("// Generated by the Cantonese Zig backend.\n");
        self.push_raw("const rt = @import(\"runtime.zig\");\n\n");

        for class in &classes {
            let name = class_name(class)?;
            let id = self.classes.get(&name).unwrap();
            self.push_raw(&format!("var {}: rt.Value = .{{ .nil = {{}} }};\n", id));
        }
        if !classes.is_empty() {
            self.push_raw("\n");
        }

        for function in &functions {
            self.codegen_function(function)?;
            self.push_raw("\n");
        }

        for (zig_name, method) in &method_definitions {
            self.codegen_callable(zig_name, &method.args, &method.class_blocks)?;
            self.push_raw("\n");
        }

        self.push_raw("pub fn main() void {\n");
        let saved_tab = self.tab.clone();
        self.tab = "    ".to_string();

        let body: Vec<Exp> = stats
            .iter()
            .filter(|stat| !matches!(stat, Exp::FunctionDef(_)))
            .cloned()
            .collect();
        let mut vars = Vec::new();
        collect_assigned(&body, &mut vars);
        let saved_locals = std::mem::take(&mut self.locals);
        self.locals.extend(vars.iter().cloned());
        for var in vars {
            let id = self.ident(&var);
            self.emit_line(&format!("var {}: rt.Value = rt.nilValue();", id), None);
            self.emit_line(&format!("rt.keep({});", id), None);
        }
        for stat in &body {
            self.codegen_stat(stat)?;
        }
        self.locals = saved_locals;

        self.tab = saved_tab;
        self.push_raw("}\n");
        Ok(self.code.clone())
    }

    fn function_zig_name(&self, function: &FunctionDefStat) -> Result<String, CodegenError> {
        match &*function.name_exp {
            Exp::Id(IdExp { name, .. }) => {
                self.functions.get(name).cloned().ok_or_else(|| {
                    CodegenError::Unsupported(format!("unknown function `{}`", name))
                })
            }
            _ => Err(CodegenError::Unsupported(
                "function name must be an identifier".to_string(),
            )),
        }
    }

    fn function_args(&mut self, args: &[Exp]) -> Result<Vec<(String, String)>, CodegenError> {
        let mut params = Vec::new();
        for arg in args {
            let name = match arg {
                Exp::Id(IdExp { name, .. }) => name.clone(),
                Exp::Annotation(annotation) => match annotation.exp.as_ref() {
                    Exp::Id(IdExp { name, .. }) => name.clone(),
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "function parameter must be an identifier".to_string(),
                        ));
                    }
                },
                _ => {
                    return Err(CodegenError::Unsupported(
                        "function parameter must be an identifier".to_string(),
                    ));
                }
            };
            let id = self.ident(&name);
            params.push((name, id));
        }
        Ok(params)
    }

    fn codegen_function(&mut self, function: &FunctionDefStat) -> Result<(), CodegenError> {
        let zig_name = self.function_zig_name(function)?;
        self.codegen_callable(&zig_name, &function.args, &function.blocks)
    }

    fn codegen_callable(
        &mut self,
        zig_name: &str,
        args: &[Exp],
        blocks: &[Exp],
    ) -> Result<(), CodegenError> {
        let params = self.function_args(args)?;
        let arg_ids: Vec<String> = params.iter().map(|(_, id)| id.clone()).collect();

        let mut vars = Vec::new();
        collect_assigned(blocks, &mut vars);
        let assigned_ids: Vec<String> = vars.iter().map(|var| self.ident(var)).collect();

        let saved_locals = std::mem::take(&mut self.locals);
        self.locals
            .extend(params.iter().map(|(name, _)| name.clone()));
        self.locals.extend(vars.iter().cloned());

        self.push_raw(&format!("fn {}(args: rt.Args) rt.Value {{\n", zig_name));
        let saved_tab = self.tab.clone();
        self.tab = "    ".to_string();

        if params.is_empty() {
            self.emit_line("_ = args;", None);
        }
        for (index, (name, id)) in params.iter().enumerate() {
            let keyword = if assigned_ids.contains(id) {
                "var"
            } else {
                "const"
            };
            self.emit_line(
                &format!(
                    "{} {}: rt.Value = rt.arg(args, {}, {});",
                    keyword,
                    id,
                    zig_escape_string(name),
                    index
                ),
                None,
            );
            self.emit_line(&format!("rt.keep({});", id), None);
        }
        for var in vars {
            let id = self.ident(&var);
            if !arg_ids.contains(&id) {
                self.emit_line(&format!("var {}: rt.Value = rt.nilValue();", id), None);
                self.emit_line(&format!("rt.keep({});", id), None);
            }
        }

        self.emit_line("{", None);
        self.tab.push_str("    ");
        self.function_depth += 1;
        for stat in blocks {
            self.codegen_stat(stat)?;
        }
        self.function_depth -= 1;
        self.tab = "    ".to_string();

        self.emit_line("}", None);
        self.emit_line("return rt.nilValue();", None);
        self.tab = saved_tab;
        self.locals = saved_locals;
        self.push_raw("}\n");
        Ok(())
    }

    fn codegen_stat(&mut self, stat: &Exp) -> Result<(), CodegenError> {
        match stat {
            Exp::Print(PrintStat { args, .. }) => {
                let values = self.exprs(args)?;
                self.emit_stat(
                    &format!("rt.printValues(&[_]rt.Value{{{}}});", values.join(", ")),
                    stat,
                );
            }
            Exp::Exit(_) => {
                self.emit_stat("rt.exit(0);", stat);
            }
            Exp::Pass(_) => {
                self.emit_stat("_ = {};", stat);
            }
            Exp::Break(_) => {
                self.emit_stat("break;", stat);
            }
            Exp::Continue(_) => {
                self.emit_stat("continue;", stat);
            }
            Exp::AssignStat(AssignStat {
                var_list, exp_list, ..
            })
            | Exp::AssignBlock(AssignBlockStat {
                var_list, exp_list, ..
            }) => {
                for (var, exp) in var_list.iter().zip(exp_list.iter()) {
                    self.codegen_assign(var, exp, stat)?;
                }
            }
            Exp::If(IfStat {
                if_exp,
                if_block,
                elif_exps,
                elif_blocks,
                else_blocks,
                ..
            }) => {
                let cond = self.expr(if_exp)?;
                self.emit_stat(&format!("if (rt.truthy({})) {{", cond), stat);
                self.codegen_block(if_block)?;
                for (elif_exp, elif_block) in elif_exps.iter().zip(elif_blocks.iter()) {
                    let cond = self.expr(elif_exp)?;
                    self.emit_line(&format!("}} else if (rt.truthy({})) {{", cond), stat.pos());
                    self.codegen_block(elif_block)?;
                }
                if !else_blocks.is_empty() {
                    self.emit_line("} else {", stat.pos());
                    self.codegen_block(&else_blocks[0])?;
                }
                self.emit_line("}", stat.pos());
            }
            Exp::While(WhileStat {
                cond_exp, blocks, ..
            }) => {
                let cond = self.expr(cond_exp)?;
                self.emit_stat(&format!("while (rt.truthy({})) {{", cond), stat);
                self.codegen_block(blocks)?;
                self.emit_line("}", stat.pos());
            }
            Exp::For(ForStat {
                var,
                from_exp,
                to_exp,
                blocks,
                ..
            }) => {
                let var_id = match &**var {
                    Exp::Id(IdExp { name, .. }) => self.ident(name),
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "for-loop variable must be an identifier".to_string(),
                        ));
                    }
                };
                let from = self.expr(from_exp)?;
                let to = self.expr(to_exp)?;
                self.emit_stat("{", stat);
                let saved_tab = self.tab.clone();
                self.tab.push_str("    ");
                self.emit_line(&format!("{} = {};", var_id, from), None);
                self.emit_line(
                    &format!(
                        "while (rt.truthy(rt.lt({}, {}))) : ({} = rt.add({}, rt.integer(1))) {{",
                        var_id, to, var_id, var_id
                    ),
                    None,
                );
                self.codegen_block(blocks)?;
                self.emit_line("}", None);
                self.tab = saved_tab;
                self.emit_line("}", None);
            }
            Exp::ForEach(ForEachStat {
                id_list,
                exp_list,
                blocks,
                ..
            }) => {
                if id_list.len() != 1 || exp_list.len() != 1 {
                    return Err(CodegenError::Unsupported(
                        "only single-target for-each loops are supported by the Zig backend"
                            .to_string(),
                    ));
                }
                let id = match &id_list[0] {
                    Exp::Id(IdExp { name, .. }) => self.ident(name),
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "for-each variable must be an identifier".to_string(),
                        ));
                    }
                };
                let iterable = self.expr(&exp_list[0])?;
                let list = self.fresh_temp("list");
                let index = self.fresh_temp("index");
                self.emit_stat("{", stat);
                let saved_tab = self.tab.clone();
                self.tab.push_str("    ");
                self.emit_line(
                    &format!("const {} = rt.expectList({});", list, iterable),
                    None,
                );
                self.emit_line(&format!("var {}: usize = 0;", index), None);
                self.emit_line(
                    &format!("while ({} < {}.len) : ({} += 1) {{", index, list, index),
                    None,
                );
                self.tab.push_str("    ");
                self.emit_line(&format!("{} = {}.items[{}];", id, list, index), None);
                for block in blocks {
                    self.codegen_stat(block)?;
                }
                self.tab = saved_tab.clone();
                self.emit_line("}", None);
                self.tab = saved_tab;
                self.emit_line("}", None);
            }
            Exp::FunctionDef(_) => {
                return Err(CodegenError::Unsupported(
                    "nested function definitions are not supported by the Zig backend".to_string(),
                ));
            }
            Exp::Return(ReturnStat { exps, .. }) => {
                if self.function_depth == 0 {
                    return Err(CodegenError::Unsupported(
                        "`return` outside a function is not supported by the Zig backend"
                            .to_string(),
                    ));
                }
                match exps.len() {
                    0 => self.emit_stat("return rt.nilValue();", stat),
                    1 => {
                        let value = self.expr(&exps[0])?;
                        self.emit_stat(&format!("return {};", value), stat);
                    }
                    _ => {
                        let value = self.make_list_expr(exps)?;
                        self.emit_stat(&format!("return {};", value), stat);
                    }
                }
            }
            Exp::Assign(AssignExp { exp1, exp2, .. }) => {
                self.codegen_assign(exp1.as_ref(), exp2.as_ref(), stat)?;
            }
            Exp::Type(TypeStat { exps, .. }) => {
                if let Some(exp) = exps.first() {
                    let value = self.expr(exp)?;
                    self.emit_stat(
                        &format!(
                            "rt.printValues(&[_]rt.Value{{rt.string(rt.typeName({}))}});",
                            value
                        ),
                        stat,
                    );
                }
            }
            Exp::ClassDef(ClassDefStat {
                class_name: name_exp,
                class_extend,
                class_blocks,
                ..
            }) => {
                let name = match &**name_exp {
                    Exp::Id(IdExp { name, .. }) => name.clone(),
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "class name must be an identifier".to_string(),
                        ));
                    }
                };
                let class_var = match self.classes.get(&name) {
                    Some(id) => id.clone(),
                    None => self.ident(&name),
                };
                let parent = match class_extend.first() {
                    Some(exp) => match exp {
                        Exp::Id(IdExp { name, .. }) => self
                            .classes
                            .get(name)
                            .cloned()
                            .unwrap_or_else(|| "rt.nilValue()".to_string()),
                        _ => self.expr(exp)?,
                    },
                    None => "rt.nilValue()".to_string(),
                };

                self.emit_stat(
                    &format!(
                        "{} = rt.classNew({}, {});",
                        class_var,
                        zig_string_literal(&format!("\"{}\"", name))?,
                        parent
                    ),
                    stat,
                );
                self.emit_line(
                    &format!("rt.envSet({}, {});", zig_escape_string(&name), class_var),
                    stat.pos(),
                );

                for block in class_blocks {
                    match block {
                        Exp::AttrDef(AttrDefStat { attrs_list, .. }) => {
                            for attr in attrs_list {
                                let attr = attr_def_name(attr)?;
                                self.emit_line(
                                    &format!(
                                        "rt.classAddAttr({}, {}, rt.nilValue());",
                                        class_var,
                                        zig_escape_string(&attr)
                                    ),
                                    stat.pos(),
                                );
                            }
                        }
                        Exp::MethodDef(method) => {
                            let method_name = method_name(method)?;
                            let key = format!("{}::{}", name, method_name);
                            let zig_name = self.methods.get(&key).cloned().ok_or_else(|| {
                                CodegenError::Unsupported(format!(
                                    "unknown method `{}` on class `{}`",
                                    method_name, name
                                ))
                            })?;
                            self.emit_line(
                                &format!(
                                    "rt.classAddMethod({}, {}, &{});",
                                    class_var,
                                    zig_escape_string(&method_name),
                                    zig_name
                                ),
                                stat.pos(),
                            );
                        }
                        Exp::Pass(_) => {}
                        other => {
                            return Err(CodegenError::Unsupported(format!(
                                "class body expression is not supported by the Zig backend yet: {}",
                                exp_kind(other)
                            )));
                        }
                    }
                }
            }
            Exp::MacroDef(_) => {}
            _ => {
                let value = self.expr(stat)?;
                self.emit_stat(&format!("_ = {};", value), stat);
            }
        }
        Ok(())
    }

    fn codegen_assign(&mut self, var: &Exp, exp: &Exp, stat: &Exp) -> Result<(), CodegenError> {
        let value = self.expr(exp)?;
        match var {
            Exp::Id(IdExp { name, .. }) => {
                let id = self.ident(name);
                self.emit_stat(&format!("{} = {};", id, value), stat);
                if self.function_depth == 0 {
                    self.emit_line(
                        &format!("rt.envSet({}, {});", zig_escape_string(name), id),
                        stat.pos(),
                    );
                }
            }
            Exp::ListAccess(ListAccessExp {
                prefix_exp,
                key_exp,
                ..
            }) => {
                let container = self.expr(prefix_exp)?;
                let key = self.expr(key_exp)?;
                self.emit_stat(
                    &format!("rt.setIndex({}, {}, {});", container, key, value),
                    stat,
                );
            }
            Exp::ObjectAccess(ObjectAccessExp {
                prefix_exp,
                key_exp,
                ..
            }) => {
                let object = self.expr(prefix_exp)?;
                let name = match key_exp.as_ref() {
                    Exp::Id(IdExp { name, .. }) => name,
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "attribute assignment requires an identifier".to_string(),
                        ));
                    }
                };
                let name = zig_escape_string(name);
                self.emit_stat(
                    &format!("rt.setAttr({}, {}, {});", object, name, value),
                    stat,
                );
            }
            _ => {
                return Err(CodegenError::Unsupported(
                    "unsupported assignment target".to_string(),
                ));
            }
        }
        Ok(())
    }

    fn codegen_block(&mut self, blocks: &[Exp]) -> Result<(), CodegenError> {
        let saved = self.tab.clone();
        self.tab.push_str("    ");
        for stat in blocks {
            self.codegen_stat(stat)?;
        }
        self.tab = saved;
        Ok(())
    }

    fn exprs(&mut self, exps: &[Exp]) -> Result<Vec<String>, CodegenError> {
        exps.iter().map(|exp| self.expr(exp)).collect()
    }

    fn make_list_expr(&mut self, exps: &[Exp]) -> Result<String, CodegenError> {
        let values = self.exprs(exps)?;
        Ok(format!(
            "rt.listFrom(&[_]rt.Value{{{}}})",
            values.join(", ")
        ))
    }

    /// Build a `rt.Args` literal, separating positional arguments from
    /// keyword arguments written as `name=value`.
    fn call_args(&mut self, args: &[Exp]) -> Result<String, CodegenError> {
        let mut positional = Vec::new();
        let mut named_keys = Vec::new();
        let mut named_values = Vec::new();
        for arg in args {
            match arg {
                Exp::Assign(AssignExp { exp1, exp2, .. }) => {
                    let key = match exp1.as_ref() {
                        Exp::Id(IdExp { name, .. }) => name,
                        _ => {
                            return Err(CodegenError::Unsupported(
                                "keyword argument name must be an identifier".to_string(),
                            ));
                        }
                    };
                    named_keys.push(zig_escape_string(key));
                    named_values.push(self.expr(exp2)?);
                }
                _ => positional.push(self.expr(arg)?),
            }
        }
        Ok(format!(
            ".{{ .positional = &[_]rt.Value{{{}}}, .named_keys = &[_][]const u8{{{}}}, .named_values = &[_]rt.Value{{{}}} }}",
            positional.join(", "),
            named_keys.join(", "),
            named_values.join(", ")
        ))
    }

    fn call_expr(&mut self, callee: &Exp, args: &[Exp]) -> Result<String, CodegenError> {
        match callee {
            Exp::Id(IdExp { name, .. }) => {
                if let Some(zig_callee) = self.functions.get(name).cloned() {
                    let call_args = self.call_args(args)?;
                    Ok(format!("{}({})", zig_callee, call_args))
                } else {
                    let call_args = self.call_args(args)?;
                    Ok(format!(
                        "rt.callValue(rt.envGet({}), {})",
                        zig_escape_string(name),
                        call_args
                    ))
                }
            }
            Exp::ObjectAccess(ObjectAccessExp {
                prefix_exp,
                key_exp,
                ..
            }) => {
                let method = match key_exp.as_ref() {
                    Exp::Id(IdExp { name, .. }) => name.clone(),
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "method name must be an identifier".to_string(),
                        ));
                    }
                };

                let object = self.expr(prefix_exp)?;
                let call_args = self.call_args(args)?;
                Ok(format!(
                    "rt.callMethod({}, {}, {})",
                    object,
                    zig_escape_string(&method),
                    call_args
                ))
            }
            _ => Err(CodegenError::Unsupported(
                "indirect function calls are not supported by the Zig backend".to_string(),
            )),
        }
    }

    fn instantiate_class(&mut self, class: &str, args: &[Exp]) -> Result<String, CodegenError> {
        let class_var = self.classes.get(class).cloned().ok_or_else(|| {
            CodegenError::Unsupported(format!(
                "unknown class `{}` cannot be instantiated by the Zig backend",
                class
            ))
        })?;

        let mut keys = Vec::new();
        let mut values = Vec::new();
        for arg in args {
            match arg {
                Exp::Assign(AssignExp { exp1, exp2, .. }) => {
                    let key = match exp1.as_ref() {
                        Exp::Id(IdExp { name, .. }) => name.clone(),
                        _ => {
                            return Err(CodegenError::Unsupported(
                                "class constructor keyword must be an identifier".to_string(),
                            ));
                        }
                    };
                    keys.push(zig_escape_string(&key));
                    values.push(self.expr(exp2)?);
                }
                _ => {
                    return Err(CodegenError::Unsupported(
                        "class instantiation requires keyword arguments like `field=value`"
                            .to_string(),
                    ));
                }
            }
        }

        Ok(format!(
            "rt.classInstantiate({}, &[_][]const u8{{{}}}, &[_]rt.Value{{{}}})",
            class_var,
            keys.join(", "),
            values.join(", ")
        ))
    }

    pub fn expr(&mut self, exp: &Exp) -> Result<String, CodegenError> {
        match exp {
            Exp::String(StringExp { s, .. }) => {
                Ok(format!("rt.string({})", zig_string_literal(s)?))
            }
            Exp::Numeral(NumeralExp { val, .. }) => Ok(numeral_expr(val)),
            Exp::Id(IdExp { name, .. }) => match name.as_str() {
                "啱" => Ok("rt.boolean(true)".to_string()),
                "唔啱" => Ok("rt.boolean(false)".to_string()),
                "桔" => Ok("rt.nilValue()".to_string()),
                _ => {
                    if self.locals.contains(name) || self.classes.contains_key(name) {
                        Ok(self.ident(name))
                    } else {
                        Ok(format!("rt.envGet({})", zig_escape_string(name)))
                    }
                }
            },
            Exp::True(TrueExp { .. }) => Ok("rt.boolean(true)".to_string()),
            Exp::False(FalseExp { .. }) => Ok("rt.boolean(false)".to_string()),
            Exp::Null(NullExp { .. }) => Ok("rt.nilValue()".to_string()),
            Exp::Parens(ParensExp { exp, .. }) => {
                let inner = self.expr(exp)?;
                Ok(format!("({})", inner))
            }
            Exp::Annotation(annotation) => self.expr(&annotation.exp),
            Exp::Binop(BinopExp { op, exp1, exp2, .. }) => {
                let left = self.expr(exp1)?;
                let right = self.expr(exp2)?;
                let op = op.trim();
                let call = match op {
                    "+" => "add",
                    "-" => "sub",
                    "*" => "mul",
                    "/" => "div",
                    "//" => "floorDiv",
                    "%" => "mod",
                    "**" => "pow",
                    "==" | "!=" => "eq",
                    "<" => "lt",
                    "<=" => "le",
                    ">" => "gt",
                    ">=" => "ge",
                    "and" => "andValue",
                    "or" => "orValue",
                    _ => {
                        return Err(CodegenError::Unsupported(format!(
                            "binary operator `{}` is not supported by the Zig backend",
                            op
                        )));
                    }
                };
                if op == "!=" {
                    Ok(format!("rt.not(rt.eq({}, {}))", left, right))
                } else {
                    Ok(format!("rt.{}({}, {})", call, left, right))
                }
            }
            Exp::Unop(UnopExp { op, exp, .. }) => {
                let value = self.expr(exp)?;
                let call = match op.as_str() {
                    "-" => "neg",
                    "not" => "not",
                    "~" => "bitNot",
                    _ => {
                        return Err(CodegenError::Unsupported(format!(
                            "unary operator `{}` is not supported by the Zig backend",
                            op
                        )));
                    }
                };
                Ok(format!("rt.{}({})", call, value))
            }
            Exp::Concat(ConcatExp { exps, .. }) => {
                let values = self.exprs(exps)?;
                if values.is_empty() {
                    return Ok("rt.string(\"\")".to_string());
                }
                let mut iter = values.into_iter();
                let mut result = iter.next().unwrap();
                for value in iter {
                    result = format!("rt.concat({}, {})", result, value);
                }
                Ok(result)
            }
            Exp::List(ListExp { elem_exps, .. }) => self.make_list_expr(elem_exps),
            Exp::Map(MapExp { elem_exps, .. }) => {
                let mut keys = Vec::new();
                let mut values = Vec::new();
                for elem in elem_exps {
                    match elem {
                        Exp::Mapping(MappingExp { exp1, exp2, .. }) => {
                            keys.push(self.expr(exp1)?);
                            values.push(self.expr(exp2)?);
                        }
                        _ => {
                            return Err(CodegenError::Unsupported(
                                "the Zig backend only supports maps with `key ==> value` entries"
                                    .to_string(),
                            ));
                        }
                    }
                }
                Ok(format!(
                    "rt.mapFrom(&[_]rt.Value{{{}}}, &[_]rt.Value{{{}}})",
                    keys.join(", "),
                    values.join(", ")
                ))
            }
            Exp::Mapping(_) => Err(CodegenError::Unsupported(
                "mapping expressions are only supported inside map literals in the Zig backend"
                    .to_string(),
            )),
            Exp::ListAccess(ListAccessExp {
                prefix_exp,
                key_exp,
                ..
            }) => {
                let container = self.expr(prefix_exp)?;
                let key = self.expr(key_exp)?;
                Ok(format!("rt.index({}, {})", container, key))
            }
            Exp::ObjectAccess(ObjectAccessExp {
                prefix_exp,
                key_exp,
                ..
            }) => {
                let object = self.expr(prefix_exp)?;
                let name = match key_exp.as_ref() {
                    Exp::Id(IdExp { name, .. }) => name,
                    _ => {
                        return Err(CodegenError::Unsupported(
                            "attribute access requires an identifier".to_string(),
                        ));
                    }
                };
                Ok(format!("rt.attr({}, {})", object, zig_escape_string(name)))
            }
            Exp::FuncCall(FuncCallExp {
                prefix_exp, args, ..
            }) => match prefix_exp.as_ref() {
                Exp::Id(IdExp { name, .. }) if self.classes.contains_key(name) => {
                    self.instantiate_class(name, args)
                }
                _ => self.call_expr(prefix_exp, args),
            },
            Exp::IfElse(IfElseExp {
                if_cond_exp,
                if_exp,
                else_exp,
                ..
            }) => {
                let cond = self.expr(if_cond_exp)?;
                let then_value = self.expr(if_exp)?;
                let else_value = self.expr(else_exp)?;
                Ok(format!(
                    "(if (rt.truthy({})) {} else {})",
                    cond, then_value, else_value
                ))
            }
            Exp::Assign(_) => Err(CodegenError::Unsupported(
                "assignment expressions are not supported by the Zig backend".to_string(),
            )),
            Exp::Lambda(_) => Err(CodegenError::Unsupported(
                "lambdas are not supported by the Zig backend".to_string(),
            )),
            Exp::Names(NamesExp { .. }) => Err(CodegenError::Unsupported(
                "qualified names are not supported by the Zig backend".to_string(),
            )),
            Exp::VarArg(_) => Err(CodegenError::Unsupported(
                "varargs are not supported by the Zig backend".to_string(),
            )),
            Exp::AttrAccess(_) => Err(CodegenError::Unsupported(
                "attribute access suffix is not supported by the Zig backend".to_string(),
            )),
            Exp::MetaId(_) | Exp::PatRep(_) | Exp::BlockRep(_) => Err(CodegenError::Unsupported(
                "macro-related expression node is not supported by the Zig backend".to_string(),
            )),
            _ => Err(CodegenError::Unsupported(format!(
                "expression form cannot be used as a value in the Zig backend yet: {}",
                exp_kind(exp)
            ))),
        }
    }
}

fn numeral_expr(value: &str) -> String {
    if let Ok(integer) = value.parse::<i64>() {
        return format!("rt.integer({})", integer);
    }
    if let Some(hex) = value
        .strip_prefix("0x")
        .or_else(|| value.strip_prefix("0X"))
    {
        if let Ok(integer) = i64::from_str_radix(hex, 16) {
            return format!("rt.integer({})", integer);
        }
    }
    if let Some(binary) = value
        .strip_prefix("0b")
        .or_else(|| value.strip_prefix("0B"))
    {
        if let Ok(integer) = i64::from_str_radix(binary, 2) {
            return format!("rt.integer({})", integer);
        }
    }
    if let Some(octal) = value
        .strip_prefix("0o")
        .or_else(|| value.strip_prefix("0O"))
    {
        if let Ok(integer) = i64::from_str_radix(octal, 8) {
            return format!("rt.integer({})", integer);
        }
    }
    if let Ok(float) = value.parse::<f64>() {
        return format!("rt.floating({:?})", float);
    }
    format!("rt.floating(@as(f64, {}))", value)
}

/// Convert a Cantonese string literal (which includes its surrounding quotes)
/// into a Zig string literal.
fn zig_string_literal(raw: &str) -> Result<String, CodegenError> {
    let bytes = raw.as_bytes();
    if bytes.len() < 2 {
        return Err(CodegenError::Unsupported(
            "malformed string literal".to_string(),
        ));
    }
    let quote = bytes[0];
    if (quote != b'"' && quote != b'\'') || bytes[bytes.len() - 1] != quote {
        return Err(CodegenError::Unsupported(
            "malformed string literal".to_string(),
        ));
    }

    Ok(zig_escape_string(&raw[1..raw.len() - 1]))
}

/// Collect every identifier assigned in a block.  The Zig backend hoists these
/// declarations so values remain visible across nested `if`/loop bodies.
fn collect_assigned(stats: &[Exp], out: &mut Vec<String>) {
    fn add(name: &str, out: &mut Vec<String>) {
        if !out.iter().any(|existing| existing == name) {
            out.push(name.to_string());
        }
    }

    for stat in stats {
        match stat {
            Exp::AssignStat(AssignStat {
                var_list, exp_list, ..
            })
            | Exp::AssignBlock(AssignBlockStat {
                var_list, exp_list, ..
            }) => {
                for var in var_list {
                    if let Exp::Id(IdExp { name, .. }) = var {
                        add(name, out);
                    }
                }
                for exp in exp_list {
                    collect_expr_assigned(exp, out);
                }
            }
            Exp::If(IfStat {
                if_exp,
                if_block,
                elif_exps,
                elif_blocks,
                else_blocks,
                ..
            }) => {
                collect_expr_assigned(if_exp, out);
                collect_assigned(if_block, out);
                for exp in elif_exps {
                    collect_expr_assigned(exp, out);
                }
                for block in elif_blocks {
                    collect_assigned(block, out);
                }
                for block in else_blocks {
                    collect_assigned(block, out);
                }
            }
            Exp::While(WhileStat {
                cond_exp, blocks, ..
            }) => {
                collect_expr_assigned(cond_exp, out);
                collect_assigned(blocks, out);
            }
            Exp::For(ForStat {
                var,
                from_exp,
                to_exp,
                blocks,
                ..
            }) => {
                if let Exp::Id(IdExp { name, .. }) = &**var {
                    add(name, out);
                }
                collect_expr_assigned(from_exp, out);
                collect_expr_assigned(to_exp, out);
                collect_assigned(blocks, out);
            }
            Exp::ForEach(ForEachStat {
                id_list,
                exp_list,
                blocks,
                ..
            }) => {
                for id in id_list {
                    if let Exp::Id(IdExp { name, .. }) = id {
                        add(name, out);
                    }
                }
                for exp in exp_list {
                    collect_expr_assigned(exp, out);
                }
                collect_assigned(blocks, out);
            }
            Exp::Print(PrintStat { args, .. }) => {
                for exp in args {
                    collect_expr_assigned(exp, out);
                }
            }
            Exp::FuncCall(_) | Exp::Assign(_) => collect_expr_assigned(stat, out),
            Exp::Return(ReturnStat { exps, .. }) => {
                for exp in exps {
                    collect_expr_assigned(exp, out);
                }
            }
            _ => {}
        }
    }
}

fn collect_expr_assigned(exp: &Exp, out: &mut Vec<String>) {
    match exp {
        Exp::Assign(assign) => {
            if let Exp::Id(IdExp { name, .. }) = assign.exp1.as_ref() {
                if !out.iter().any(|existing| existing == name) {
                    out.push(name.clone());
                }
            }
            collect_expr_assigned(&assign.exp2, out);
        }
        Exp::Binop(BinopExp { exp1, exp2, .. }) => {
            collect_expr_assigned(exp1, out);
            collect_expr_assigned(exp2, out);
        }
        Exp::Unop(UnopExp { exp, .. }) => collect_expr_assigned(exp, out),
        Exp::Concat(ConcatExp { exps, .. }) => {
            for exp in exps {
                collect_expr_assigned(exp, out);
            }
        }
        Exp::List(ListExp { elem_exps, .. }) => {
            for exp in elem_exps {
                collect_expr_assigned(exp, out);
            }
        }
        Exp::Map(MapExp { elem_exps, .. }) => {
            for exp in elem_exps {
                collect_expr_assigned(exp, out);
            }
        }
        Exp::Mapping(MappingExp { exp1, exp2, .. }) => {
            collect_expr_assigned(exp1, out);
            collect_expr_assigned(exp2, out);
        }
        Exp::Parens(ParensExp { exp, .. }) | Exp::Annotation(AnnotationExp { exp, .. }) => {
            collect_expr_assigned(exp, out);
        }
        Exp::ListAccess(ListAccessExp {
            prefix_exp,
            key_exp,
            ..
        })
        | Exp::ObjectAccess(ObjectAccessExp {
            prefix_exp,
            key_exp,
            ..
        }) => {
            collect_expr_assigned(prefix_exp, out);
            collect_expr_assigned(key_exp, out);
        }
        Exp::FuncCall(FuncCallExp {
            prefix_exp, args, ..
        }) => {
            collect_expr_assigned(prefix_exp, out);
            collect_call_args(args, out);
        }
        Exp::IfElse(IfElseExp {
            if_cond_exp,
            if_exp,
            else_exp,
            ..
        }) => {
            collect_expr_assigned(if_cond_exp, out);
            collect_expr_assigned(if_exp, out);
            collect_expr_assigned(else_exp, out);
        }
        _ => {}
    }
}

/// Walk call arguments.  A `name=value` argument is a keyword argument, not an
/// assignment expression, so only its value expression is visited.
fn collect_call_args(args: &[Exp], out: &mut Vec<String>) {
    for arg in args {
        match arg {
            Exp::Assign(assign) => collect_expr_assigned(&assign.exp2, out),
            _ => collect_expr_assigned(arg, out),
        }
    }
}

fn class_name(class: &ClassDefStat) -> Result<String, CodegenError> {
    match &*class.class_name {
        Exp::Id(IdExp { name, .. }) => Ok(name.clone()),
        _ => Err(CodegenError::Unsupported(
            "class name must be an identifier".to_string(),
        )),
    }
}

fn method_name(method: &MethodDefStat) -> Result<String, CodegenError> {
    match &*method.name_exp {
        Exp::Id(IdExp { name, .. }) => Ok(name.clone()),
        _ => Err(CodegenError::Unsupported(
            "method name must be an identifier".to_string(),
        )),
    }
}

fn attr_def_name(attr: &Exp) -> Result<String, CodegenError> {
    match attr {
        Exp::Annotation(AnnotationExp { exp, .. }) => match exp.as_ref() {
            Exp::Id(IdExp { name, .. }) => Ok(name.clone()),
            _ => Err(CodegenError::Unsupported(
                "attribute name must be an identifier".to_string(),
            )),
        },
        Exp::Id(IdExp { name, .. }) => Ok(name.clone()),
        _ => Err(CodegenError::Unsupported(
            "attribute name must be an identifier".to_string(),
        )),
    }
}

fn exp_kind(exp: &Exp) -> &'static str {
    match exp {
        Exp::FuncCall(_) => "function call",
        Exp::If(_) => "if",
        Exp::Print(_) => "print",
        Exp::Pass(_) => "pass",
        Exp::Assign(_) => "assignment expression",
        Exp::AssignStat(_) => "assign",
        Exp::AssignBlock(_) => "assign block",
        Exp::For(_) => "for",
        Exp::ForEach(_) => "for-each",
        Exp::While(_) => "while",
        Exp::FunctionDef(_) => "function definition",
        Exp::FuncTypeDef(_) => "function type definition",
        Exp::MethodDef(_) => "method definition",
        Exp::AttrDef(_) => "attribute definition",
        Exp::ClassDef(_) => "class definition",
        Exp::Import(_) => "import",
        Exp::Raise(_) => "raise",
        Exp::Try(_) => "try",
        Exp::Global(_) => "global",
        Exp::Break(_) => "break",
        Exp::Continue(_) => "continue",
        Exp::Type(_) => "type",
        Exp::Assert(_) => "assert",
        Exp::Return(_) => "return",
        Exp::Del(_) => "del",
        Exp::Cmd(_) => "shell command",
        Exp::MethodCall(_) => "method call",
        Exp::Match(_) => "match",
        Exp::Exit(_) => "exit",
        Exp::MacroDef(_) => "macro definition",
        _ => "expression",
    }
}

/// Compile Cantonese source into Zig source and a line map.
pub fn to_zig(source: &str, filename: &str) -> Result<(String, LineMap), CodegenError> {
    let mut lexer = Lexer::new(filename.to_string(), source);
    let tokens = lexer.tokenize_all()?;
    let mut parser = CanParser::new(&tokens, filename);
    let stats = StatParser::parse_stats(&mut parser)?;
    let stats = modules::expand_imports(stats, filename)?;
    let mut codegen = ZigCodegen::new();
    codegen.codegen_program(&stats)?;
    Ok(codegen.into_code_and_line_map())
}

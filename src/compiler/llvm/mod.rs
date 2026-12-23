//! LLVM IR code generator for Cantonese.

use std::collections::HashMap;

use inkwell::builder::Builder;
use inkwell::context::Context;
use inkwell::module::{Linkage, Module};
use inkwell::types::BasicTypeEnum;
use inkwell::values::{
    BasicMetadataValueEnum, BasicValueEnum, FloatValue, FunctionValue, IntValue, PointerValue,
};
use inkwell::{AddressSpace, FloatPredicate, IntPredicate};

use crate::ast::{
    AnnotationExp, AssignBlockStat, AssignStat, BindingExp, BinopExp, Exp, FalseExp, IdExp,
    NumeralExp, ParensExp, PrintStat, StringExp, TrueExp, UnopExp,
};
use crate::compiler::CodegenError;
use crate::compiler::modules::expand_imports;
use crate::lexer::Lexer;
use crate::parser::{Parser as CanParser, StatParser};
use crate::typecheck::{Type, TypeChecker, TypedProgram};

fn llvm_err<T: std::fmt::Display>(err: T) -> CodegenError {
    CodegenError::Llvm(err.to_string())
}

/// LLVM IR generator for a typed Cantonese program.
pub struct LlvmCodegen<'ctx> {
    context: &'ctx Context,
    module: Module<'ctx>,
    builder: Builder<'ctx>,
    typed: TypedProgram,
    allocas: HashMap<String, PointerValue<'ctx>>,
    var_types: HashMap<String, Type>,
    id_map: HashMap<String, String>,
    next_id: usize,
    next_global: usize,
    printf: FunctionValue<'ctx>,
    exit_fn: FunctionValue<'ctx>,
    empty_string: PointerValue<'ctx>,
    true_string: PointerValue<'ctx>,
    false_string: PointerValue<'ctx>,
}

impl<'ctx> LlvmCodegen<'ctx> {
    pub fn new(context: &'ctx Context, typed: TypedProgram) -> Self {
        let module = context.create_module("cantonese");
        let builder = context.create_builder();

        let i32_type = context.i32_type();
        let ptr_type = context.ptr_type(AddressSpace::default());

        let printf_type = i32_type.fn_type(&[ptr_type.into()], true);
        let printf = module.add_function("printf", printf_type, Some(Linkage::External));

        let exit_type = context.void_type().fn_type(&[i32_type.into()], false);
        let exit_fn = module.add_function("exit", exit_type, Some(Linkage::External));

        let empty_string = add_string_global(context, &module, "", "str.empty");
        let true_string = add_string_global(context, &module, "True", "str.true");
        let false_string = add_string_global(context, &module, "False", "str.false");

        Self {
            context,
            module,
            builder,
            typed,
            allocas: HashMap::new(),
            var_types: HashMap::new(),
            id_map: HashMap::new(),
            next_id: 0,
            next_global: 0,
            printf,
            exit_fn,
            empty_string,
            true_string,
            false_string,
        }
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

    fn type_of(&self, exp: &Exp) -> Type {
        self.typed.type_of(exp).cloned().unwrap_or(Type::Any)
    }

    fn llvm_type(&self, ty: &Type) -> Result<BasicTypeEnum<'ctx>, CodegenError> {
        match ty {
            Type::Int => Ok(self.context.i64_type().into()),
            Type::Float => Ok(self.context.f64_type().into()),
            Type::Bool => Ok(self.context.bool_type().into()),
            Type::String => Ok(self.context.ptr_type(AddressSpace::default()).into()),
            other => Err(CodegenError::Unsupported(format!(
                "type `{other:?}` is not supported by the LLVM backend yet"
            ))),
        }
    }

    fn default_value(&self, ty: &Type) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        match ty {
            Type::Int => Ok(self.context.i64_type().const_zero().into()),
            Type::Float => Ok(self.context.f64_type().const_zero().into()),
            Type::Bool => Ok(self.context.bool_type().const_zero().into()),
            Type::String => Ok(self.empty_string.into()),
            other => Err(CodegenError::Unsupported(format!(
                "cannot create a default value for type `{other:?}`"
            ))),
        }
    }

    fn create_string_global(&mut self, value: &str, prefix: &str) -> PointerValue<'ctx> {
        let id = self.next_global;
        self.next_global += 1;
        add_string_global(self.context, &self.module, value, &format!("{prefix}.{id}"))
    }

    fn is_terminated(&self) -> bool {
        self.builder
            .get_insert_block()
            .map_or(true, |block| block.get_terminator().is_some())
    }

    /// Generate the complete LLVM IR module.
    pub fn codegen_program(&mut self, stats: &[Exp]) -> Result<(), CodegenError> {
        let i32_type = self.context.i32_type();
        let main_type = i32_type.fn_type(&[], false);
        let main_fn = self.module.add_function("main", main_type, None);
        let entry = self.context.append_basic_block(main_fn, "entry");
        self.builder.position_at_end(entry);

        let vars = collect_var_types(stats, &self.typed);
        for (name, ty) in vars {
            let llvm_ty = self.llvm_type(&ty)?;
            let id = self.ident(&name);
            let alloca = self.builder.build_alloca(llvm_ty, &id).map_err(llvm_err)?;
            let default = self.default_value(&ty)?;
            self.builder
                .build_store(alloca, default)
                .map_err(llvm_err)?;
            self.allocas.insert(name.clone(), alloca);
            self.var_types.insert(name, ty);
        }

        for stat in stats {
            if self.is_terminated() {
                break;
            }
            self.codegen_stat(stat)?;
        }

        if !self.is_terminated() {
            let zero = i32_type.const_int(0, false);
            self.builder.build_return(Some(&zero)).map_err(llvm_err)?;
        }

        Ok(())
    }

    fn codegen_stat(&mut self, stat: &Exp) -> Result<(), CodegenError> {
        match stat {
            Exp::Print(PrintStat { args, .. }) => self.codegen_print(args),
            Exp::Pass(_) | Exp::MacroDef(_) => Ok(()),
            Exp::Exit(_) => {
                let zero = self.context.i32_type().const_zero();
                self.builder
                    .build_call(self.exit_fn, &[zero.into()], "")
                    .map_err(llvm_err)?;
                self.builder.build_unreachable().map_err(llvm_err)?;
                Ok(())
            }
            Exp::AssignStat(AssignStat {
                var_list, exp_list, ..
            })
            | Exp::AssignBlock(AssignBlockStat {
                var_list, exp_list, ..
            }) => {
                for (var, exp) in var_list.iter().zip(exp_list.iter()) {
                    self.codegen_assign(var, exp)?;
                }
                Ok(())
            }
            Exp::Binding(BindingExp { exp1, exp2, .. }) => self.codegen_assign(exp1, exp2),
            other => Err(CodegenError::Unsupported(format!(
                "statement kind `{}` is not supported by the LLVM backend yet",
                exp_kind(other)
            ))),
        }
    }

    fn codegen_assign(&mut self, var: &Exp, exp: &Exp) -> Result<(), CodegenError> {
        let name = match var {
            Exp::Id(IdExp { name, .. }) => name.clone(),
            Exp::Annotation(AnnotationExp { exp, .. }) => match exp.as_ref() {
                Exp::Id(IdExp { name, .. }) => name.clone(),
                _ => {
                    return Err(CodegenError::Unsupported(
                        "assignment target must be an identifier".to_string(),
                    ));
                }
            },
            _ => {
                return Err(CodegenError::Unsupported(
                    "only identifier assignment is supported by the LLVM backend yet".to_string(),
                ));
            }
        };

        let alloca = self.allocas.get(&name).copied().ok_or_else(|| {
            CodegenError::Unsupported(format!("unknown variable `{name}` in LLVM backend"))
        })?;

        let value_type = self.type_of(exp);
        let target_type = match self.type_of(var) {
            Type::Any | Type::Unknown => value_type.clone(),
            ty => ty,
        };
        let value = self.expr(exp)?;
        let value = self.coerce(value, &value_type, &target_type)?;
        self.builder.build_store(alloca, value).map_err(llvm_err)?;
        Ok(())
    }

    fn codegen_print(&mut self, args: &[Exp]) -> Result<(), CodegenError> {
        let mut fmt = String::new();
        let mut values: Vec<BasicMetadataValueEnum<'ctx>> = Vec::new();

        for (index, arg) in args.iter().enumerate() {
            if index > 0 {
                fmt.push(' ');
            }
            let ty = self.type_of(arg);
            let value = self.expr(arg)?;
            match ty {
                Type::Int => {
                    fmt.push_str("%lld");
                    let value = self.to_int_value(value, &ty)?;
                    values.push(value.into());
                }
                Type::Float => {
                    fmt.push_str("%.17g");
                    let value = self.to_float_value(value, &ty)?;
                    values.push(value.into());
                }
                Type::Bool => {
                    fmt.push_str("%s");
                    let condition = self.as_int_condition(value)?;
                    let selected = self
                        .builder
                        .build_select(condition, self.true_string, self.false_string, "bool_str")
                        .map_err(llvm_err)?;
                    let ptr = match selected {
                        BasicValueEnum::PointerValue(ptr) => ptr,
                        _ => {
                            return Err(CodegenError::Llvm(
                                "expected pointer from bool select".to_string(),
                            ));
                        }
                    };
                    values.push(ptr.into());
                }
                Type::String => {
                    fmt.push_str("%s");
                    let ptr = self.as_pointer(value)?;
                    values.push(ptr.into());
                }
                other => {
                    return Err(CodegenError::Unsupported(format!(
                        "printing a value of type `{other:?}` is not supported by the LLVM backend yet"
                    )));
                }
            }
        }

        fmt.push('\n');
        let fmt_ptr = self.create_string_global(&fmt, "fmt");
        let mut call_args: Vec<BasicMetadataValueEnum<'ctx>> = vec![fmt_ptr.into()];
        call_args.extend(values);
        self.builder
            .build_call(self.printf, &call_args, "printf")
            .map_err(llvm_err)?;
        Ok(())
    }

    fn expr(&mut self, exp: &Exp) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        match exp {
            Exp::String(StringExp { s, .. }) => {
                let value = decode_string_literal(s)?;
                let ptr = self.create_string_global(&value, "str");
                Ok(ptr.into())
            }
            Exp::Numeral(NumeralExp { val, .. }) => {
                if matches!(self.type_of(exp), Type::Float) {
                    let value = float_literal(val)?;
                    Ok(self.context.f64_type().const_float(value).into())
                } else {
                    let value = integer_literal(val)?;
                    Ok(self.context.i64_type().const_int(value as u64, true).into())
                }
            }
            Exp::True(TrueExp { .. }) => Ok(self.context.bool_type().const_int(1, false).into()),
            Exp::False(FalseExp { .. }) => Ok(self.context.bool_type().const_int(0, false).into()),
            Exp::Id(IdExp { name, .. }) => match name.as_str() {
                "啱" => Ok(self.context.bool_type().const_int(1, false).into()),
                "唔啱" => Ok(self.context.bool_type().const_int(0, false).into()),
                _ => {
                    let alloca = self.allocas.get(name).copied().ok_or_else(|| {
                        CodegenError::Unsupported(format!(
                            "unknown identifier `{name}` in the LLVM backend"
                        ))
                    })?;
                    let ty = self.var_types.get(name).cloned().unwrap_or(Type::Any);
                    let llvm_ty = self.llvm_type(&ty)?;
                    self.builder
                        .build_load(llvm_ty, alloca, name)
                        .map_err(llvm_err)
                }
            },
            Exp::Parens(ParensExp { exp, .. }) => self.expr(exp),
            Exp::Annotation(AnnotationExp { exp, .. }) => self.expr(exp),
            Exp::Binop(BinopExp { op, exp1, exp2, .. }) => self.codegen_binop(exp, op, exp1, exp2),
            Exp::Unop(UnopExp { op, exp, .. }) => {
                let ty = self.type_of(exp);
                let value = self.expr(exp)?;
                match op.trim() {
                    "-" => match value {
                        BasicValueEnum::IntValue(value) => self
                            .builder
                            .build_int_neg(value, "neg")
                            .map_err(llvm_err)
                            .map(Into::into),
                        BasicValueEnum::FloatValue(value) => self
                            .builder
                            .build_float_neg(value, "fneg")
                            .map_err(llvm_err)
                            .map(Into::into),
                        _ => Err(CodegenError::Unsupported(format!(
                            "unary `-` is not supported for `{ty:?}` in the LLVM backend"
                        ))),
                    },
                    "not" => {
                        let value = self.as_int_condition(value)?;
                        self.builder
                            .build_not(value, "not")
                            .map_err(llvm_err)
                            .map(Into::into)
                    }
                    "~" => {
                        let value = self.to_int_value(value, &ty)?;
                        self.builder
                            .build_not(value, "bitnot")
                            .map_err(llvm_err)
                            .map(Into::into)
                    }
                    other => Err(CodegenError::Unsupported(format!(
                        "unary operator `{other}` is not supported by the LLVM backend"
                    ))),
                }
            }
            other => Err(CodegenError::Unsupported(format!(
                "expression kind `{}` is not supported by the LLVM backend yet",
                exp_kind(other)
            ))),
        }
    }

    fn codegen_binop(
        &mut self,
        exp: &Exp,
        op: &str,
        exp1: &Exp,
        exp2: &Exp,
    ) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        let op = op.trim();
        let left_ty = self.type_of(exp1);
        let right_ty = self.type_of(exp2);
        let result_ty = self.type_of(exp);
        let left = self.expr(exp1)?;
        let right = self.expr(exp2)?;

        match op {
            "and" => {
                let left = self.as_int_condition(left)?;
                let right = self.as_int_condition(right)?;
                return self
                    .builder
                    .build_and(left, right, "and")
                    .map_err(llvm_err)
                    .map(Into::into);
            }
            "or" => {
                let left = self.as_int_condition(left)?;
                let right = self.as_int_condition(right)?;
                return self
                    .builder
                    .build_or(left, right, "or")
                    .map_err(llvm_err)
                    .map(Into::into);
            }
            "==" | "!=" | "<" | "<=" | ">" | ">=" => {
                return self.codegen_compare(op, &left_ty, &right_ty, left, right);
            }
            "+" | "-" | "*" | "/" | "//" | "%" => {
                let float_math = matches!(result_ty, Type::Float)
                    || matches!(left_ty, Type::Float)
                    || matches!(right_ty, Type::Float);

                if float_math {
                    let left = self.to_float_value(left, &left_ty)?;
                    let right = self.to_float_value(right, &right_ty)?;
                    let value = match op {
                        "+" => self
                            .builder
                            .build_float_add(left, right, "fadd")
                            .map_err(llvm_err)?,
                        "-" => self
                            .builder
                            .build_float_sub(left, right, "fsub")
                            .map_err(llvm_err)?,
                        "*" => self
                            .builder
                            .build_float_mul(left, right, "fmul")
                            .map_err(llvm_err)?,
                        "/" => self
                            .builder
                            .build_float_div(left, right, "fdiv")
                            .map_err(llvm_err)?,
                        "//" => {
                            let div = self
                                .builder
                                .build_float_div(left, right, "fdiv")
                                .map_err(llvm_err)?;
                            self.build_floor(div)?
                        }
                        "%" => self
                            .builder
                            .build_float_rem(left, right, "frem")
                            .map_err(llvm_err)?,
                        _ => unreachable!(),
                    };
                    return Ok(value.into());
                }

                let left = self.to_int_value(left, &left_ty)?;
                let right = self.to_int_value(right, &right_ty)?;
                let value = match op {
                    "+" => self.builder.build_int_add(left, right, "add"),
                    "-" => self.builder.build_int_sub(left, right, "sub"),
                    "*" => self.builder.build_int_mul(left, right, "mul"),
                    "/" | "//" => self.builder.build_int_signed_div(left, right, "sdiv"),
                    "%" => self.builder.build_int_signed_rem(left, right, "srem"),
                    _ => unreachable!(),
                }
                .map_err(llvm_err)?;
                return Ok(value.into());
            }
            other => Err(CodegenError::Unsupported(format!(
                "binary operator `{other}` is not supported by the LLVM backend"
            ))),
        }
    }

    fn codegen_compare(
        &mut self,
        op: &str,
        left_ty: &Type,
        right_ty: &Type,
        left: BasicValueEnum<'ctx>,
        right: BasicValueEnum<'ctx>,
    ) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        if matches!(left_ty, Type::String) && matches!(right_ty, Type::String) {
            let left = self.as_pointer(left)?;
            let right = self.as_pointer(right)?;
            let i64_type = self.context.i64_type();
            let left = self
                .builder
                .build_ptr_to_int(left, i64_type, "lptr")
                .map_err(llvm_err)?;
            let right = self
                .builder
                .build_ptr_to_int(right, i64_type, "rptr")
                .map_err(llvm_err)?;
            let predicate = match op {
                "==" => IntPredicate::EQ,
                "!=" => IntPredicate::NE,
                _ => {
                    return Err(CodegenError::Unsupported(
                        "only == and != are supported for strings in the LLVM backend".to_string(),
                    ));
                }
            };
            return self
                .builder
                .build_int_compare(predicate, left, right, "strcmp")
                .map_err(llvm_err)
                .map(Into::into);
        }

        let use_float = matches!(left_ty, Type::Float) || matches!(right_ty, Type::Float);
        if use_float {
            let left = self.to_float_value(left, left_ty)?;
            let right = self.to_float_value(right, right_ty)?;
            let predicate = match op {
                "==" => FloatPredicate::OEQ,
                "!=" => FloatPredicate::ONE,
                "<" => FloatPredicate::OLT,
                "<=" => FloatPredicate::OLE,
                ">" => FloatPredicate::OGT,
                ">=" => FloatPredicate::OGE,
                _ => unreachable!(),
            };
            return self
                .builder
                .build_float_compare(predicate, left, right, "fcmp")
                .map_err(llvm_err)
                .map(Into::into);
        }

        let left = self.to_int_value(left, left_ty)?;
        let right = self.to_int_value(right, right_ty)?;
        let predicate = match op {
            "==" => IntPredicate::EQ,
            "!=" => IntPredicate::NE,
            "<" => IntPredicate::SLT,
            "<=" => IntPredicate::SLE,
            ">" => IntPredicate::SGT,
            ">=" => IntPredicate::SGE,
            _ => unreachable!(),
        };
        self.builder
            .build_int_compare(predicate, left, right, "cmp")
            .map_err(llvm_err)
            .map(Into::into)
    }

    fn coerce(
        &self,
        value: BasicValueEnum<'ctx>,
        from: &Type,
        to: &Type,
    ) -> Result<BasicValueEnum<'ctx>, CodegenError> {
        if from == to || matches!(to, Type::Any | Type::Unknown) {
            return Ok(value);
        }
        match to {
            Type::Int => Ok(self.to_int_value(value, from)?.into()),
            Type::Float => Ok(self.to_float_value(value, from)?.into()),
            Type::Bool => match value {
                BasicValueEnum::IntValue(inner) if inner.get_type().get_bit_width() == 1 => {
                    Ok(value)
                }
                BasicValueEnum::IntValue(inner) => {
                    let zero = inner.get_type().const_zero();
                    self.builder
                        .build_int_compare(IntPredicate::NE, inner, zero, "tobool")
                        .map_err(llvm_err)
                        .map(Into::into)
                }
                _ => Err(CodegenError::Unsupported(format!(
                    "cannot convert `{from:?}` to bool in the LLVM backend"
                ))),
            },
            Type::String => match value {
                BasicValueEnum::PointerValue(_) => Ok(value),
                _ => Err(CodegenError::Unsupported(format!(
                    "cannot convert `{from:?}` to string in the LLVM backend"
                ))),
            },
            other => Err(CodegenError::Unsupported(format!(
                "cannot convert to type `{other:?}` in the LLVM backend"
            ))),
        }
    }

    fn to_int_value(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<IntValue<'ctx>, CodegenError> {
        match value {
            BasicValueEnum::IntValue(value) => {
                let width = value.get_type().get_bit_width();
                if width == 64 {
                    Ok(value)
                } else if width == 1 {
                    self.builder
                        .build_int_z_extend(value, self.context.i64_type(), "zext")
                        .map_err(llvm_err)
                } else {
                    self.builder
                        .build_int_cast_sign_flag(value, self.context.i64_type(), true, "sext")
                        .map_err(llvm_err)
                }
            }
            BasicValueEnum::FloatValue(value) => self
                .builder
                .build_float_to_signed_int(value, self.context.i64_type(), "ftoi")
                .map_err(llvm_err),
            _ => Err(CodegenError::Unsupported(format!(
                "cannot convert `{ty:?}` to integer in the LLVM backend"
            ))),
        }
    }

    fn to_float_value(
        &self,
        value: BasicValueEnum<'ctx>,
        ty: &Type,
    ) -> Result<FloatValue<'ctx>, CodegenError> {
        match value {
            BasicValueEnum::FloatValue(value) => Ok(value),
            BasicValueEnum::IntValue(value) => {
                let value = if value.get_type().get_bit_width() == 1 {
                    self.builder
                        .build_int_z_extend(value, self.context.i64_type(), "zext")
                        .map_err(llvm_err)?
                } else {
                    value
                };
                self.builder
                    .build_signed_int_to_float(value, self.context.f64_type(), "itof")
                    .map_err(llvm_err)
            }
            _ => Err(CodegenError::Unsupported(format!(
                "cannot convert `{ty:?}` to float in the LLVM backend"
            ))),
        }
    }

    fn as_int_condition(
        &self,
        value: BasicValueEnum<'ctx>,
    ) -> Result<IntValue<'ctx>, CodegenError> {
        match value {
            BasicValueEnum::IntValue(value) if value.get_type().get_bit_width() == 1 => Ok(value),
            BasicValueEnum::IntValue(value) => {
                let zero = value.get_type().const_zero();
                self.builder
                    .build_int_compare(IntPredicate::NE, value, zero, "cond")
                    .map_err(llvm_err)
            }
            _ => Err(CodegenError::Unsupported(
                "expected a boolean value in the LLVM backend".to_string(),
            )),
        }
    }

    fn as_pointer(&self, value: BasicValueEnum<'ctx>) -> Result<PointerValue<'ctx>, CodegenError> {
        match value {
            BasicValueEnum::PointerValue(ptr) => Ok(ptr),
            _ => Err(CodegenError::Unsupported(
                "expected a string/pointer value in the LLVM backend".to_string(),
            )),
        }
    }

    fn build_floor(&self, value: FloatValue<'ctx>) -> Result<FloatValue<'ctx>, CodegenError> {
        let f64_type = self.context.f64_type();
        let function = self
            .module
            .get_function("llvm.floor.f64")
            .unwrap_or_else(|| {
                let fn_type = f64_type.fn_type(&[f64_type.into()], false);
                self.module
                    .add_function("llvm.floor.f64", fn_type, Some(Linkage::External))
            });
        let call = self
            .builder
            .build_call(function, &[value.into()], "floor")
            .map_err(llvm_err)?;
        match call.try_as_basic_value().basic() {
            Some(BasicValueEnum::FloatValue(value)) => Ok(value),
            _ => Err(CodegenError::Llvm(
                "llvm.floor.f64 did not return a float".to_string(),
            )),
        }
    }
}

fn add_string_global<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    value: &str,
    name: &str,
) -> PointerValue<'ctx> {
    let bytes = value.as_bytes();
    let array_type = context.i8_type().array_type((bytes.len() + 1) as u32);
    let global = module.add_global(array_type, None, name);
    global.set_initializer(&context.const_string(bytes, true));
    global.as_pointer_value()
}

fn ident_name(exp: &Exp) -> Option<String> {
    match exp {
        Exp::Id(IdExp { name, .. }) => Some(name.clone()),
        Exp::Annotation(AnnotationExp { exp, .. }) => ident_name(exp),
        _ => None,
    }
}

fn add_target_type(var: &Exp, typed: &TypedProgram, out: &mut Vec<(String, Type)>) {
    let (name, ty) = match var {
        Exp::Id(IdExp { name, .. }) => (
            name.clone(),
            typed.type_of(var).cloned().unwrap_or(Type::Any),
        ),
        Exp::Annotation(AnnotationExp { exp, .. }) => {
            let Some(name) = ident_name(exp) else {
                return;
            };
            let ty = typed
                .type_of(var)
                .cloned()
                .or_else(|| typed.type_of(exp).cloned())
                .unwrap_or(Type::Any);
            (name, ty)
        }
        _ => return,
    };
    if !out.iter().any(|(existing, _)| existing == &name) {
        out.push((name, ty));
    }
}

fn collect_var_types(stats: &[Exp], typed: &TypedProgram) -> Vec<(String, Type)> {
    let mut out = Vec::new();
    for stat in stats {
        collect_var_types_stat(stat, typed, &mut out);
    }
    out
}

fn collect_var_types_block(blocks: &[Exp], typed: &TypedProgram, out: &mut Vec<(String, Type)>) {
    for stat in blocks {
        collect_var_types_stat(stat, typed, out);
    }
}

fn collect_var_types_stat(stat: &Exp, typed: &TypedProgram, out: &mut Vec<(String, Type)>) {
    match stat {
        Exp::AssignStat(AssignStat {
            var_list, exp_list, ..
        })
        | Exp::AssignBlock(AssignBlockStat {
            var_list, exp_list, ..
        }) => {
            for var in var_list {
                add_target_type(var, typed, out);
            }
            for exp in exp_list {
                collect_var_types_expr(exp, typed, out);
            }
        }
        Exp::Print(PrintStat { args, .. }) => {
            for arg in args {
                collect_var_types_expr(arg, typed, out);
            }
        }
        Exp::Binding(BindingExp { exp1, exp2, .. }) => {
            add_target_type(exp1, typed, out);
            collect_var_types_expr(exp2, typed, out);
        }
        Exp::If(stat) => {
            collect_var_types_expr(&stat.if_exp, typed, out);
            collect_var_types_block(&stat.if_block, typed, out);
            for exp in &stat.elif_exps {
                collect_var_types_expr(exp, typed, out);
            }
            for block in &stat.elif_blocks {
                collect_var_types_block(block, typed, out);
            }
            for block in &stat.else_blocks {
                collect_var_types_block(block, typed, out);
            }
        }
        Exp::While(stat) => {
            collect_var_types_expr(&stat.cond_exp, typed, out);
            collect_var_types_block(&stat.blocks, typed, out);
        }
        Exp::For(stat) => {
            collect_var_types_expr(&stat.from_exp, typed, out);
            collect_var_types_expr(&stat.to_exp, typed, out);
            collect_var_types_block(&stat.blocks, typed, out);
        }
        other => collect_var_types_expr(other, typed, out),
    }
}

fn collect_var_types_expr(exp: &Exp, typed: &TypedProgram, out: &mut Vec<(String, Type)>) {
    match exp {
        Exp::Binding(BindingExp { exp1, exp2, .. }) => {
            add_target_type(exp1, typed, out);
            collect_var_types_expr(exp2, typed, out);
        }
        Exp::Binop(BinopExp { exp1, exp2, .. }) => {
            collect_var_types_expr(exp1, typed, out);
            collect_var_types_expr(exp2, typed, out);
        }
        Exp::Unop(UnopExp { exp, .. })
        | Exp::Parens(ParensExp { exp, .. })
        | Exp::Annotation(AnnotationExp { exp, .. }) => {
            collect_var_types_expr(exp, typed, out);
        }
        _ => {}
    }
}

fn exp_kind(exp: &Exp) -> &'static str {
    match exp {
        Exp::FuncCall(_) => "function call",
        Exp::If(_) => "if",
        Exp::Print(_) => "print",
        Exp::Pass(_) => "pass",
        Exp::Binding(_) => "binding expression",
        Exp::AssignStat(_) => "assign",
        Exp::AssignBlock(_) => "assign block",
        Exp::For(_) => "for",
        Exp::While(_) => "while",
        Exp::FunctionDef(_) => "function definition",
        Exp::ClassDef(_) => "class definition",
        Exp::Return(_) => "return",
        Exp::Break(_) => "break",
        Exp::Continue(_) => "continue",
        Exp::Exit(_) => "exit",
        Exp::MacroDef(_) => "macro definition",
        _ => "expression",
    }
}

fn integer_literal(value: &str) -> Result<i64, CodegenError> {
    let cleaned = value.replace('_', "");
    if let Ok(integer) = cleaned.parse::<i64>() {
        return Ok(integer);
    }
    if let Some(hex) = cleaned
        .strip_prefix("0x")
        .or_else(|| cleaned.strip_prefix("0X"))
    {
        if let Ok(integer) = i64::from_str_radix(hex, 16) {
            return Ok(integer);
        }
    }
    if let Some(binary) = cleaned
        .strip_prefix("0b")
        .or_else(|| cleaned.strip_prefix("0B"))
    {
        if let Ok(integer) = i64::from_str_radix(binary, 2) {
            return Ok(integer);
        }
    }
    if let Some(octal) = cleaned
        .strip_prefix("0o")
        .or_else(|| cleaned.strip_prefix("0O"))
    {
        if let Ok(integer) = i64::from_str_radix(octal, 8) {
            return Ok(integer);
        }
    }
    Err(CodegenError::Unsupported(format!(
        "invalid integer literal `{value}`"
    )))
}

fn float_literal(value: &str) -> Result<f64, CodegenError> {
    let cleaned = value.replace('_', "");
    cleaned
        .parse::<f64>()
        .map_err(|_| CodegenError::Unsupported(format!("invalid float literal `{value}`")))
}

fn decode_string_literal(raw: &str) -> Result<String, CodegenError> {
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

    let inner = &raw[1..raw.len() - 1];
    let mut out = String::new();
    let mut chars = inner.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('t') => out.push('\t'),
            Some('r') => out.push('\r'),
            Some('0') => out.push('\0'),
            Some('\\') => out.push('\\'),
            Some('"') => out.push('"'),
            Some('\'') => out.push('\''),
            Some('x') => {
                let mut hex = String::new();
                while hex.len() < 2 {
                    match chars.peek() {
                        Some(&c) if c.is_ascii_hexdigit() => {
                            hex.push(c);
                            chars.next();
                        }
                        _ => break,
                    }
                }
                if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                    out.push(byte as char);
                } else {
                    out.push('\\');
                    out.push('x');
                }
            }
            Some(other) => {
                out.push('\\');
                out.push(other);
            }
            None => out.push('\\'),
        }
    }
    Ok(out)
}

/// Compile Cantonese source into LLVM IR text.
pub fn to_llvm(source: &str, filename: &str) -> Result<String, CodegenError> {
    let mut lexer = Lexer::new(filename.to_string(), source);
    let tokens = lexer.tokenize_all()?;
    let mut parser = CanParser::new(&tokens, filename);
    let stats = StatParser::parse_stats(&mut parser)?;
    let stats = expand_imports(stats, filename)?;
    let typed = TypeChecker::check_program_typed(&stats);
    if typed.has_errors() {
        return Err(CodegenError::TypeError(format!("{:?}", typed.errors)));
    }

    let context = Context::create();
    let mut codegen = LlvmCodegen::new(&context, typed);
    codegen.codegen_program(&stats)?;
    codegen
        .module
        .verify()
        .map_err(|err| CodegenError::Llvm(err.to_string()))?;
    Ok(codegen.module.print_to_string().to_string())
}

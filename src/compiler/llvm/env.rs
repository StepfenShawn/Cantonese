use std::collections::HashMap;

use inkwell::AddressSpace;
use inkwell::context::Context;
use inkwell::module::{Linkage, Module};
use inkwell::values::{FunctionValue, PointerValue};

#[derive(Clone, Copy)]
pub enum LlvmValue<'ctx> {
    Func(FunctionValue<'ctx>),
    Point(PointerValue<'ctx>),
}

impl<'ctx> LlvmValue<'ctx> {
    pub fn as_function(&self) -> Option<FunctionValue<'ctx>> {
        match self {
            LlvmValue::Func(f) => Some(*f),
            LlvmValue::Point(_) => None,
        }
    }

    pub fn as_pointer(&self) -> Option<PointerValue<'ctx>> {
        match self {
            LlvmValue::Point(p) => Some(*p),
            LlvmValue::Func(_) => None,
        }
    }
}

pub fn create_llvm_env<'ctx>(
    context: &'ctx Context,
    module: &Module<'ctx>,
    env_map: &mut HashMap<String, LlvmValue<'ctx>>,
) {
    let i32_type = context.i32_type();
    let ptr_type = context.ptr_type(AddressSpace::default());

    let printf_type = i32_type.fn_type(&[ptr_type.into()], true);
    let printf = module.add_function("printf", printf_type, Some(Linkage::External));

    env_map.insert("printf".into(), LlvmValue::Func(printf));
    let exit_type = context.void_type().fn_type(&[i32_type.into()], false);
    let exit_fn = module.add_function("exit", exit_type, Some(Linkage::External));
    env_map.insert("exit".into(), LlvmValue::Func(exit_fn));

    let empty_string = add_string_global(context, &module, "", "str.empty");
    env_map.insert("empty_string".into(), LlvmValue::Point(empty_string));
    let true_string = add_string_global(context, &module, "True", "str.true");
    env_map.insert("true_string".into(), LlvmValue::Point(true_string));
    let false_string = add_string_global(context, &module, "False", "str.false");
    env_map.insert("false_string".into(), LlvmValue::Point(false_string));
}

pub fn add_string_global<'ctx>(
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

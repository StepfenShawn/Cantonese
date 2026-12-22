use crate::ast::{Exp, ExtendStat};
use crate::compile_time::CompileTimeFn;
use crate::parser::ExpParser;
use crate::parser::ParseError;

pub struct CallPythonFn;

impl CompileTimeFn for CallPythonFn {
    fn name(&self) -> &str {
        "Py"
    }

    fn execute(&self, parser: &mut crate::parser::Parser) -> Result<Exp, ParseError> {
        let native_code = ExpParser::parse_exp(parser)?;
        match native_code {
            Exp::String(s) => Ok(Exp::Extend(ExtendStat {
                code: s.s[1..s.s.len() - 1].to_owned(),
                pos: s.pos,
            })),
            _ => {
                println!("{:?}", native_code);
                todo!()
            }
        }
    }
}

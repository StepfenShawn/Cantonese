use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[cfg(feature = "llvm")]
use cantonese_rs::compiler::llvm::to_llvm;

struct Options {
    path: PathBuf,
    output: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut path = None;
    let mut output = None;
    let mut index = 1;

    while index < args.len() {
        match args[index].as_str() {
            "-o" | "--output" => {
                let value = args
                    .get(index + 1)
                    .ok_or_else(|| "`-o` requires an output path".to_string())?;
                output = Some(PathBuf::from(value));
                index += 2;
            }
            value if value.starts_with('-') => {
                return Err(format!("unknown option: {value}"));
            }
            value => {
                if path.is_some() {
                    return Err(format!("unexpected argument: {value}"));
                }
                path = Some(PathBuf::from(value));
                index += 1;
            }
        }
    }

    let path =
        path.ok_or_else(|| "Usage: cantonese [file] [-compile] [-run] [-o output]".to_string())?;
    Ok(Options { path, output })
}

fn build_llvm(options: &Options, llvm_ir: &str) -> Result<PathBuf, String> {
    let dir_path = format!("./.cantonese_out/cantonese-llvm-{}", std::process::id());
    let dir = Path::new(&dir_path);
    fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {}", dir.display(), e))?;

    let stem = options
        .path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("main");
    let ll_path = dir.join(format!("{stem}.ll"));
    fs::write(&ll_path, llvm_ir)
        .map_err(|e| format!("failed to write generated LLVM IR: {}", e))?;

    let executable = match &options.output {
        Some(path) => path.clone(),
        None => PathBuf::from(format!("{}{}", stem, env::consts::EXE_SUFFIX)),
    };

    let status = Command::new("clang-20")
        .arg(&ll_path)
        .arg("-O2")
        .arg("-o")
        .arg(&executable)
        .status()
        .map_err(|e| format!("failed to invoke `clang`: {}", e))?;

    if !status.success() {
        return Err(format!("`clang` exited with status {}", status));
    }
    Ok(executable)
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let options = match parse_args(&args) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(1);
        }
    };

    let source = match fs::read_to_string(&options.path) {
        Ok(source) => source,
        Err(error) => {
            eprintln!("failed to read {}: {}", options.path.display(), error);
            std::process::exit(1);
        }
    };
    #[cfg(feature = "llvm")]
    let llvm_ir = match to_llvm(&source, &options.path.to_string_lossy()) {
        Ok(ir) => ir,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };

    #[cfg(feature = "llvm")]
    println!("{}", llvm_ir);

    #[cfg(feature = "llvm")]
    match build_llvm(&options, &llvm_ir) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
}

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use cantonese_rs::compiler::zig::{RUNTIME_ZIG, to_zig};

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

fn materialise_runtime(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("failed to create {}: {}", dir.display(), e))?;
    fs::write(dir.join("runtime.zig"), RUNTIME_ZIG)
        .map_err(|e| format!("failed to write runtime.zig: {}", e))?;
    Ok(())
}

fn build_zig(options: &Options, zig_code: &str) -> Result<PathBuf, String> {
    let dir = env::temp_dir().join(format!("cantonese-zig-{}", std::process::id()));
    materialise_runtime(&dir)?;

    let stem = options
        .path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("main");
    let zig_path = dir.join(format!("{stem}.zig"));
    fs::write(&zig_path, zig_code).map_err(|e| format!("failed to write generated Zig: {}", e))?;

    let executable = match &options.output {
        Some(path) => path.clone(),
        None => PathBuf::from(format!("{}{}", stem, env::consts::EXE_SUFFIX)),
    };

    let status = Command::new("zig")
        .arg("build-exe")
        .arg(&zig_path)
        .arg(format!("-femit-bin={}", executable.display()))
        .arg("--cache-dir")
        .arg(dir.join("zig-cache"))
        .arg("-O")
        .arg("fast")
        .status()
        .map_err(|e| format!("failed to invoke `zig`: {}", e))?;

    if !status.success() {
        return Err(format!("`zig` exited with status {}", status));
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

    let zig_code = match to_zig(&source, &options.path.to_string_lossy()) {
        Ok((code, _)) => code,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };

    println!("{}", zig_code);
    match build_zig(&options, &zig_code) {
        Ok(path) => path,
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    };
}

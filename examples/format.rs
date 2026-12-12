use dprint_plugin_apex::{Configuration, format_text};
use std::{path::Path, process::ExitCode};

fn check(path: &Path, config: &Configuration) -> Result<String, String> {
    let src = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    let out = format_text(&src, ext, config)?;
    if format_text(&out, ext, config)? != out {
        return Err("formatting is unstable".into());
    }
    Ok(out)
}

fn main() -> ExitCode {
    let config = Configuration::default();
    let paths = std::env::args_os().skip(1);
    let count = paths.len();
    if count == 0 {
        eprintln!("Usage: format <file> [file ...]");
        return ExitCode::FAILURE;
    }
    let mut status = ExitCode::SUCCESS;
    for arg in paths {
        let path = Path::new(&arg);
        match check(path, &config) {
            Ok(out) if count == 1 => print!("{out}"),
            Ok(_) => (),
            Err(e) => {
                eprintln!("{}: {e}", path.display());
                status = ExitCode::FAILURE;
            }
        }
    }
    status
}

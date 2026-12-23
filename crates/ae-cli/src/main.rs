//! The `ae` command.

mod docs;
mod new;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
usage: ae new <name> [--engine <path>]
       ae docs [--out <folder>]

  new    create a project in a folder called <name>
           --engine <path>   use a local checkout of Astra Engine instead of its repository

  docs   write a Markdown page for every public type of the workspace in this folder
           --out <folder>    where to, instead of docs/api";

fn main() -> ExitCode {
    match run(std::env::args().skip(1)) {
        Ok(message) => {
            println!("{message}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("{message}");
            ExitCode::FAILURE
        }
    }
}

fn run(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    match args.next().as_deref() {
        Some("new") => {}
        Some("docs") => return docs(args),
        Some("help" | "--help" | "-h") => return Ok(USAGE.into()),
        Some(other) => return Err(format!("unknown command `{other}`\n\n{USAGE}")),
        None => return Err(USAGE.into()),
    }
    let (mut name, mut engine) = (None, None);
    while let Some(arg) = args.next() {
        if arg == "--engine" {
            let path = args.next().ok_or("--engine needs a path")?;
            engine = Some(PathBuf::from(path));
        } else if arg.starts_with('-') || name.is_some() {
            return Err(format!("unexpected argument `{arg}`\n\n{USAGE}"));
        } else {
            name = Some(arg);
        }
    }
    let name = name.ok_or_else(|| format!("ae new needs a name\n\n{USAGE}"))?;
    let parent = std::env::current_dir().map_err(|e| format!("current folder: {e}"))?;
    let dir = new::create(&parent, &name, engine.as_deref())?;
    Ok(format!(
        "created {}\n\n  cd {name}\n  cargo run -p {name}-client",
        dir.display()
    ))
}

fn docs(mut args: impl Iterator<Item = String>) -> Result<String, String> {
    let mut out = PathBuf::from("docs/api");
    while let Some(arg) = args.next() {
        if arg != "--out" {
            return Err(format!("unexpected argument `{arg}`\n\n{USAGE}"));
        }
        out = args.next().ok_or("--out needs a folder")?.into();
    }
    let here = std::env::current_dir().map_err(|e| format!("current folder: {e}"))?;
    docs::write(&here, &out)
}

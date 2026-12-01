//! `translate` — translate the natural language inside any file
//! `uast-grammar` understands, and leave the structure of the file exactly as
//! it was.
//!
//! The command is a thin front on the `translate` library: it decides where
//! the bytes come from and where they go, works out the language the user is
//! configured for, and reports what each file's translation did. Every rule
//! about *what* is translated lives in the library.

mod cli;
mod run;

use std::process::ExitCode;

fn main() -> ExitCode {
    run::main(
        std::env::args_os(),
        &|name| std::env::var(name).ok(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
        &mut std::io::stdin(),
    )
}

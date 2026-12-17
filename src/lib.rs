pub mod cli;
pub mod engine;
pub mod host;
pub mod model;
pub mod tool;
pub mod tools;
use std::io;
pub fn run(args: impl IntoIterator<Item = std::ffi::OsString>) -> i32 {
    let mut out = io::stdout();
    let mut err = io::stderr();
    cli::run_with(args, &mut out, &mut err)
}

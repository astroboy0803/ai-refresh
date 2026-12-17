fn main() {
    let code = ai_refresh::cli::run(std::env::args_os());
    std::process::exit(code);
}

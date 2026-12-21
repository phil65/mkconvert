//! The `mkconvert` command.

fn main() {
    std::process::exit(mkconvert_cli::main_from_args(std::env::args_os()));
}

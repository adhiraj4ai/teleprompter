//! Teleprompter binary entry point. An optional argument names a Script to open.

fn main() -> eframe::Result {
    let initial_script = std::env::args_os().nth(1).map(std::path::PathBuf::from);
    teleprompter::app::run(initial_script)
}

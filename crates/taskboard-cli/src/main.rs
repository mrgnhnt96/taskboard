//! tb: the agent CLI (`tb` inside Claude sessions), the Claude Code hooks
//! (`tb hook <Event>`) and the status line (`tb statusline`).
mod client;
mod devguard;
mod gitcred;
mod hook;
mod needs;
mod preview;
mod tb;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    std::process::exit(tb::main_with(args));
}

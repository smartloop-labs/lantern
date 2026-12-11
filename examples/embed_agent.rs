//! Ship Lantern inside your own binary: the README's "Build your own agent",
//! step 2.  Built by `cargo test`, so the README's copy keeps compiling.
//!
//! cargo run --example embed_agent -- serve

fn main() -> anyhow::Result<()> {
    let argv: Vec<String> = std::env::args().collect();

    // Lantern runs its worker processes as this same executable.
    if let Some(result) = lantern::embed::run_worker(&argv) {
        return result;
    }

    match argv.get(1).map(String::as_str) {
        // The agent in the foreground. Your app starts it once, detached,
        // then talks to it over HTTP on 127.0.0.1:38540.
        Some("serve") => lantern::embed::serve("127.0.0.1", lantern::embed::default_port()),
        // ... your own CLI or UI
        _ => Ok(()),
    }
}

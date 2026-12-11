//! Ship Lantern inside your own binary, as Docent does: the README's
//! "Build your own Docent", step 2.  Built by `cargo test`, so the README's
//! copy of this code keeps compiling.
//!
//! cargo run --example embed_agent -- __agent-serve

fn main() -> anyhow::Result<()> {
    let argv: Vec<String> = std::env::args().collect();

    // Lantern's worker processes are this same executable.
    if let Some(module) = argv.get(1).and_then(|a| lantern_module(a)) {
        return run_module(module, argv[2..].to_vec());
    }
    if argv.get(1).map(String::as_str) == Some("__agent-serve") {
        // The agent in the foreground: supervised, restarted on a crash.
        let settings = lantern::config::AppSettings::new();
        std::fs::create_dir_all(settings.home_dir())?;
        return lantern::server::start_server("127.0.0.1", settings.api_port, false, true, true);
    }

    // ... your own CLI or UI. Start the agent once, detached, with
    // `<current exe> __agent-serve`, then talk to it over HTTP.
    Ok(())
}

fn lantern_module(arg: &str) -> Option<&'static str> {
    match arg {
        "__project-agent" => Some("smartloop.api.project_agent"),
        "__model-host" => Some("smartloop.model_host"),
        "__api-server" => Some("smartloop.api.main"),
        _ => None,
    }
}

fn run_module(module: &str, args: Vec<String>) -> anyhow::Result<()> {
    use clap::Parser;
    use lantern::api::project_agent::{self, ProjectAgentArgs};
    use lantern::model_host::entry::{self, ModelHostArgs};

    let argv = std::iter::once(module.to_string()).chain(args);
    match module {
        "smartloop.api.project_agent" => project_agent::main(ProjectAgentArgs::parse_from(argv)),
        "smartloop.model_host" => entry::run(ModelHostArgs::parse_from(argv)),
        _ => {
            lantern::api::run_server();
            Ok(())
        }
    }
}

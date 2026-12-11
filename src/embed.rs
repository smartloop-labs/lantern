//! Run Lantern inside your own binary.
//!
//! The agent is several processes: a supervisor that serves the API, one
//! process per project and a model host.  Lantern starts each of them as
//! `<current exe> <worker arguments>`, so the binary that embeds Lantern must
//! give those arguments back to it before parsing its own:
//!
//! ```no_run
//! fn main() -> anyhow::Result<()> {
//!     let argv: Vec<String> = std::env::args().collect();
//!     if let Some(result) = lantern::embed::run_worker(&argv) {
//!         return result;
//!     }
//!     // ... your own CLI or UI
//!     Ok(())
//! }
//! ```

use clap::Parser;

use crate::api::project_agent::{self, ProjectAgentArgs};
use crate::model_host::bench::{self, BenchArgs};
use crate::model_host::entry::{self, ModelHostArgs};

/// If `argv` (the full argument list, program name first) is one of Lantern's
/// worker processes, run it and return its result; otherwise `None`, and the
/// caller goes on with its own arguments.
pub fn run_worker(argv: &[String]) -> Option<anyhow::Result<()>> {
    let first = argv.get(1)?;
    if first == "-m" {
        let module = argv.get(2)?;
        return Some(run_module(module, &argv[3..]));
    }
    if first == crate::llms::llm_factory::PROBE_SUBCOMMAND {
        let config = argv.get(2).cloned().unwrap_or_default();
        std::process::exit(crate::llms::llm_factory::LlmFactory::run_probe(&config));
    }
    let module = worker_module(first)?;
    Some(run_module(module, &argv[2..]))
}

/// Run the agent in the foreground on `host:port`: the supervisor serving the
/// API, restarting its workers if they crash.  Start it detached from your
/// app (for example `<current exe> serve`) and talk to it over HTTP.
pub fn serve(host: &str, port: u16) -> anyhow::Result<()> {
    let settings = crate::config::AppSettings::new();
    std::fs::create_dir_all(settings.home_dir())?;
    crate::server::start_server(host, port, false, true, true)
}

/// The API port from settings (`SLP_API_PORT`, default 38540).
pub fn default_port() -> u16 {
    crate::config::AppSettings::new().api_port
}

/// The hidden subcommand a spawn site uses, mapped to the module it runs.
fn worker_module(name: &str) -> Option<&'static str> {
    match name {
        "__project-agent" => Some("smartloop.api.project_agent"),
        "__model-host" => Some("smartloop.model_host"),
        "__model-host-bench" => Some("smartloop.model_host.bench"),
        "__api-server" => Some("smartloop.api.main"),
        _ => None,
    }
}

/// Run an internal module entry point (`<exe> -m <module> [args...]`).  The
/// module names are the protocol between the agent's processes.
fn run_module(module: &str, args: &[String]) -> anyhow::Result<()> {
    let argv = std::iter::once(module.to_string()).chain(args.iter().cloned());
    match module {
        "smartloop.api.project_agent" => project_agent::main(ProjectAgentArgs::parse_from(argv)),
        "smartloop.model_host" | "smartloop.model_host.__main__" => entry::run(ModelHostArgs::parse_from(argv)),
        "smartloop.model_host.bench" => bench::run(BenchArgs::parse_from(argv)),
        "smartloop.api.main" => {
            crate::api::run_server();
            Ok(())
        }
        other => anyhow::bail!("No module named {other}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn maps_hidden_subcommands() {
        assert_eq!(worker_module("__project-agent"), Some("smartloop.api.project_agent"));
        assert_eq!(worker_module("__model-host"), Some("smartloop.model_host"));
        assert_eq!(worker_module("__api-server"), Some("smartloop.api.main"));
        assert_eq!(worker_module("chat"), None);
    }

    #[test]
    fn leaves_other_arguments_to_the_caller() {
        assert!(run_worker(&args(&["app"])).is_none());
        assert!(run_worker(&args(&["app", "chat", "hello"])).is_none());
        assert!(run_worker(&args(&["app", "-m"])).is_none());
    }

    #[test]
    fn unknown_module_is_an_error() {
        let result = run_worker(&args(&["app", "-m", "nope"])).unwrap();
        assert!(result.unwrap_err().to_string().contains("No module named nope"));
    }
}

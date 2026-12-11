<p align="center">
  <a href="https://smartloop.ai">
    <picture>
      <source media="(prefers-color-scheme: dark)" srcset="img/logo.svg" />
      <source media="(prefers-color-scheme: light)" srcset="img/logo-light.svg" />
      <img width="149" height="28" alt="Smartloop" src="img/logo.svg" />
    </picture>
  </a>
</p>
<p align="center"><b>Lantern</b>: the orchestration framework for building local AI agents. Plan, retrieve, call tools and run models on your device</p>
<p align="center">
  <a href="https://github.com/smartloop-labs/lantern/actions/workflows/build.yml"><img alt="Build" src="https://img.shields.io/github/actions/workflow/status/smartloop-labs/lantern/build.yml?branch=main&label=build"/></a>
  <a href="https://github.com/smartloop-labs/lantern/releases"><img alt="Release" src="https://img.shields.io/github/v/release/smartloop-labs/lantern"/></a>
  <a href="LICENSE"><img alt="License: BUSL-1.1" src="https://img.shields.io/badge/license-BUSL--1.1-blue.svg"/></a>
</p>

Lantern is the engine behind an AI agent, so you can build your own. Your app owns the experience: the interface, and the tools it runs on the user's machine. Lantern does the rest of each turn. It plans the turn, searches the user's documents, picks a local or hosted model, calls MCP tools, keeps the conversation and streams the answer back over an OpenAI-compatible API.

[Docent](https://github.com/smartloop-labs/docent), the local-first coding agent for the terminal, is built this way. Docent draws the terminal UI and runs `bash` and file edits; Lantern does the thinking:

<img width="822" alt="Docent, a coding agent built on Lantern: a reply editing two files, each shown as a diff, the status line and the prompt" src="img/docent.png" />

Lantern ships as a Rust crate, `lantern`, and as `slp`, the agent built from it.

## What Lantern does for your agent

- **Plans each turn.** A small orchestrator model classifies the request and decides what the turn needs: an answer, a document search, a tool call, code.
- **Routes between models.** Each step goes to the model that suits it (a small local model for routing, a vision model for images, a larger local or hosted model for code), within what the machine can hold in memory.
- **Runs models locally.** llama.cpp is built in, with Metal on macOS and Vulkan or CUDA on Linux and Windows. Models download through the API and stay on disk.
- **Retrieves from documents.** Add files to a project; Lantern indexes them with a local embedding model and cites the pages an answer used.
- **Calls tools.** It connects to MCP servers and has web search and web fetch built in. It also streams calls to *your* tools back to you to run, and continues the turn when you send the results.
- **Keeps the conversation.** Sessions, history, compaction when the context fills up, and token usage per turn.
- **Serves it all over HTTP.** An OpenAI-compatible `/v1/chat/completions`, plus endpoints for projects, documents, MCP servers, skills and models. The full reference is at `/docs` on a running agent.

## Quick start

Install and start the agent:

```bash
curl -fsSL https://smartloop.ai/install | bash   # macOS / Linux
slp agent start                                  # API on http://127.0.0.1:38540
```

On first run, set Lantern up. This creates a default project and downloads the small orchestrator model, streaming progress as Server-Sent Events:

```bash
curl -N -X POST http://127.0.0.1:38540/v1/bootstrap
```

Then ask it something:

```bash
curl -N http://127.0.0.1:38540/v1/chat/completions \
  -H 'content-type: application/json' \
  -d '{"model": "sl-mini", "stream": true, "session_id": "demo",
       "messages": [{"role": "user", "content": "What can you do?"}]}'
```

`model` names the entry point; Lantern's router picks the model that answers.

## Build your own Docent

An agent on Lantern is a client with three jobs: start the agent, send each turn, and run the tools it owns. You can talk to a separately installed `slp` over HTTP from any language. Or, as Docent does, you can ship Lantern inside your own binary so users install one thing.

### 1. Add the crate

`lantern` is not on crates.io; each release is published to the Cargo registry at `dl.smartloop.ai/crates/`. Register it in your project's `.cargo/config.toml`:

```toml
[registries.smartloop]
index = "sparse+https://dl.smartloop.ai/crates/"
```

then depend on it from that registry, with the GPU backend for your platform:

```toml
[dependencies]
lantern = { version = "1.2", registry = "smartloop", features = ["metal"] }

# Or forward the choice to your own features:
# [features]
# metal = ["lantern/metal"]
# vulkan = ["lantern/vulkan"]
# cuda = ["lantern/cuda"]
```

With no backend feature, llama.cpp runs on the CPU. Building needs CMake, libclang, fontconfig on Linux, and the Vulkan SDK when the `vulkan` feature is on.

### 2. Run the agent from your binary

The agent is several processes: a supervisor serving the API, one process per project, and a model host that keeps models loaded. Lantern starts each of them as `<current exe> <hidden subcommand>`, so your binary must hand those subcommands back to Lantern before parsing its own arguments:

```rust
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
```

The module names keep their `smartloop.` prefix: they are the protocol between the agent's processes, not crate paths. This is [`examples/embed_agent.rs`](examples/embed_agent.rs), which builds with the crate. Docent's [`src/agent.rs`](https://github.com/smartloop-labs/docent/blob/main/src/agent.rs) is the complete version, including `-m <module>` spawns, the model probe subcommand and the process set-up `slp` does first in `main`.

### 3. Set up on first run

Check `GET /health`, then `GET /v1/projects`. With no project yet, `POST /v1/bootstrap` creates one and downloads the orchestrator model. Show its progress to the user: each SSE frame carries a `status` and a `message`, and the stream ends with a `complete`, `error` or `cancelled` event. `POST /v1/init` downloads further models, and `GET /v1/models` lists what is available for this machine.

### 4. Send turns

Each turn is a `POST /v1/chat/completions` with `stream: true`. Besides the OpenAI fields, Lantern reads:

| Field | What it does |
|---|---|
| `session_id` | Keeps the conversation: Lantern adds relevant history from earlier turns. |
| `project_id` | The project whose documents, MCP servers and skills the turn uses (the current project if omitted). |
| `tools`, `tool_choice` | Tools your app runs (OpenAI function definitions). A model that calls tools well is offered them, and its calls stream back to you. |
| `messages[].attachments` | Asset ids from `POST /v1/assets`; Lantern puts their contents in front of the message. |
| `task` | The coding task this turn belongs to; with it, Lantern summarizes the task when it is done (`chat.summary`). |
| `conversation_dir` | A folder to keep this session's conversation in, such as your project's `.myagent/conversations/`. |
| `cwd` | A folder to bind the project to and index before each turn. |

### 5. Read the stream

The stream carries OpenAI `chat.completion.chunk` frames, and between them frames your UI can use, told apart by `object`:

| `object` | What it carries |
|---|---|
| `chat.completion.chunk` | The answer's text in `delta.content`; your tools' calls in `delta.tool_calls`, then `finish_reason: "tool_calls"`. |
| `chat.status` | Progress to show: a `step` (`analyze`, `search`, `tools`, ...), its `status` and a human-readable `message`. |
| `chat.citations` | The documents, web pages and MCP tools the answer drew on. |
| `chat.usage` | Tokens used by the turn, the model that answered and its context window. |
| `chat.summary` | The task summary, when `task` was sent. |
| `chat.message_id` | The id the assistant message is stored under. |

The stream ends with `data: [DONE]`.

### 6. Run your tools

When a turn ends with `finish_reason: "tool_calls"`, run the calls, then send the next request with the conversation so far: the assistant message with its `tool_calls`, and a `tool` message per call carrying its `tool_call_id` and the output. Lantern continues the turn from there. Lantern runs its own tools (web search and fetch, MCP servers) itself; only yours come back to you.

### 7. Give it knowledge and tools

- **Documents:** `POST /v1/projects/{id}/documents/upload` (multipart) or `POST /v1/projects/{id}/documents` with a path or URL; `GET` lists them with their indexing status.
- **MCP servers:** `POST /v1/projects/{id}/mcp/register`, or `/mcp/definition` with a standard MCP server definition; OAuth sign-in is handled.
- **Skills:** `POST /v1/projects/{id}/skills` adds instructions the planner can pick for a turn.
- **Projects:** `POST /v1/projects` creates one per workspace, user or repository: whatever your agent's unit of context is.

The OpenAPI document is at `/openapi.json` and a browsable reference at `/docs` on a running agent.

## Installation

To run the agent on its own as `slp`:

**macOS / Linux:**

```bash
curl -fsSL https://smartloop.ai/install | bash
```

**Windows (PowerShell):**

```powershell
irm https://smartloop.ai/install.ps1 | iex
```

**From source:**

> [!NOTE]
> Requires a [Rust toolchain](https://rustup.rs/) (1.85+), CMake and a C/C++ compiler with libclang (Xcode command line tools on macOS, `build-essential cmake libclang-dev pkg-config libfontconfig1-dev` on Debian/Ubuntu (`fontconfig-devel` on Fedora/RHEL; PDF reading's system fonts need it), Visual Studio Build Tools + LLVM on Windows). llama.cpp is compiled into the binary with the GPU backend for your platform — Metal on macOS, Vulkan on Linux/Windows (works with NVIDIA, AMD, and Intel GPUs), which additionally needs the [Vulkan SDK](https://vulkan.lunarg.com/sdk/home).

```bash
git clone https://github.com/smartloop-labs/lantern.git
cd lantern
make build   # cargo build --release with the platform's GPU backend (metal / vulkan)
make test    # verifies the CLI and runs the test suite
```

The binary lands at `target/release/slp`. Use `make build CARGO_FEATURES=` for a CPU-only build (no Vulkan SDK needed), or call cargo directly:

```bash
cargo build --release --features metal    # macOS
cargo build --release --features vulkan   # Linux / Windows
cargo install --path . --features metal   # install slp into ~/.cargo/bin
```

**Development:**

```bash
make run          # start the agent from source (cargo run --release -- agent start)
make run-debug    # same, with LOG_LEVEL=DEBUG
make run-timing   # same as run, timing each chat turn (see below)
cargo test        # full test suite (CPU build; model/network tests are #[ignore]d)
make test-unit    # unit tests only (lib + tests/unit)
make test-api     # HTTP API tests only (tests/api)
make build-binary # release build staged in dist/slp, as shipped by the installers
```

**Request timing:**

Set `SLP_TIMING` to see where a chat turn's time goes. `1`, `true` or `on` writes JSON lines to `~/.smartloop/logs/slp-timing.jsonl`; any other value is taken as the file path. Unset, nothing is timed or written. The supervisor, model host and project agents all append to the same file, and each turn also ends with a `[timing]` line in its `agent.log`.

```bash
make run-timing                  # SLP_TIMING=1 make run
make timing-summary              # one row per turn: phases, first token, LLM calls, model loads
make timing-summary REQ=req-1a2b3c4d   # every line of one turn, from every process
```

Each turn has a request id that follows it from the supervisor to the project agent and the model host. A client can send its own as `X-Request-Id` to line its logs up with these; otherwise the supervisor makes one up.

In the summary, a `*` on the index column means the turn stopped waiting for indexing at the 20s cap and answered while the pass carried on; `idx overlap` is how long indexing ran alongside the answer before pausing. Below the table come models loaded more than once (reload churn between turns) and how long indexing paused for turns.

### Uninstall

**macOS / Linux:**

```bash
curl -fsSL https://smartloop.ai/uninstall | bash
```

**Windows (PowerShell):**

```powershell
irm https://smartloop.ai/uninstall.ps1 | iex
```

## Usage

`slp` runs the Lantern agent on your machine:

```bash
slp agent start     # start the agent (API on 127.0.0.1:38540)
slp agent status    # is it running, and where
slp agent restart   # restart it, e.g. after an update
slp agent stop      # stop it
slp --help          # all commands and options
```

`start` and `restart` take `--host` and `--port` / `-p` (defaults: `$SLP_API_HOST` or `127.0.0.1`, `$SLP_API_PORT` or `38540`), `--no-service` to turn off auto-restart on crash, and `--no-supervised` to serve every project from one shared process instead of one process per project.

Projects live in `~/smartloop/<slug>`; that is where their skills and documents are copied. The API listens on loopback only and has no authentication: listening wider (`SLP_API_HOST`) is an explicit choice, made together with `SLP_API_ALLOWED_HOSTS`.

## Requirements

| Requirement | Description |
|-------------|-------------|
| OS | macOS (Apple Silicon), Linux (x86_64, arm64), or Windows (x86_64) |
| Vulkan | GPU driver with Vulkan support (optional — GPU acceleration on Linux/Windows for NVIDIA/AMD/Intel, defaults to CPU) |

> [!NOTE]
> macOS uses Metal for GPU acceleration automatically (Vulkan via MoltenVK is available as an alternative when building with `CARGO_FEATURES="metal vulkan"`). On Windows and Linux, the pre-built release uses Vulkan and ships the Vulkan loader, so any current GPU driver (NVIDIA, AMD, or Intel) is sufficient. To build from source with Vulkan support, install the [Vulkan SDK](https://vulkan.lunarg.com/sdk/home).

## Coming from `smartloop`

Lantern was developed as [smartloop-labs/smartloop](https://github.com/smartloop-labs/smartloop), and its crate was named `smartloop`. To move a project over:

- depend on `lantern` instead of `smartloop` (same registry), and forward features to `lantern/metal`, `lantern/vulkan` and `lantern/cuda`;
- replace `smartloop::` with `lantern::` in your code.

Nothing else changes: the `slp` binary, the HTTP API, the `~/.smartloop` home and the worker module names are the same.

## Contributing

Issues and pull requests are welcome. For anything larger than a small fix, please open an issue first so we can agree on the approach. Run `make test` before sending a PR, and follow the [Code of Conduct](CODE_OF_CONDUCT.md).

## Security

Please report vulnerabilities privately, not in public issues. See [SECURITY.md](SECURITY.md).

## License

Lantern is source-available under the [Business Source License 1.1](LICENSE) (`BUSL-1.1`).

- You may read, modify, self-host and use it in production, including inside your company.
- You may not offer it to third parties as a hosted or embedded commercial product that competes with Smartloop's paid offerings.
- Each version converts to the [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0) four years after it is published.

For a commercial license or questions, contact [hello@smartloop.ai](mailto:hello@smartloop.ai).

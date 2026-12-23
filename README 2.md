# agentius-rs

A reference project structure for a **single AI agent in Rust**, built on
[Rig](https://rig.rs). It is a foundation to copy from: every crate compiles,
the server boots and answers, and the agent's actual work is left open for the
next iteration.

Source-available for study. Production or commercial use requires a license;
see [LICENSE](LICENSE).

## Status: iteration 1

| | |
|---|---|
| Works now | Typed skills, tools, agent card, memory ports, Rig agent assembly, HTTP API, operator deck |
| Runs with zero backends | Yes. Unset backends are reported as not connected; memory falls back to in-process |
| Left for iteration 2 | The agent's own work, Cap'n Proto code generation and QUIC transport, streaming replies, A2A task handling, OTLP exporter, Kubernetes package |

## Structure

```
agentius-rs/
├── Cargo.toml          # workspace, pinned dependency versions, lints
├── Makefile            # touch build check test fmt clippy clean ui dev serve deploy
├── containers/         # Containerfile (Podman), build context is the repo root
├── deploy/             # fly.toml, fly.test.toml, kubernetes/ (reserved)
├── schemas/            # *.capnp: internal RPC contract
├── skills/             # *.toml: skill definitions
├── agent-card.toml     # how other agents discover this one
└── crates/
    ├── agent-core      # domain types, port traits, errors; no I/O, builds for wasm
    ├── agent-macros    # proc-macro micro-DSL: skill_id!, tool_name!, #[tool_meta]
    ├── agent-skills    # TOML -> SkillSpec -> TryFrom -> validated Skill
    ├── agent-tools     # Rig Tool impls: built-ins and calls to external services
    ├── agent-mcp       # MCP client to a catalog of servers
    ├── agent-memory    # short-term and long-term memory on TiKV; in-process for dev
    ├── agent-data      # ScyllaDB and Postgres (feature-gated)
    ├── agent-rag       # Qdrant index and embeddings through Rig
    ├── agent-objects   # RustFS through the S3 API; Arrow batches as Parquet
    ├── agent-a2a       # agent card (TOML -> A2A JSON) and the JSON-RPC envelope
    ├── agent-runtime   # Rig agent assembly: model, skills, tools, memory, hooks
    ├── agent-server    # Axum: API, agent card, serves the deck (binary: agentius)
    └── agent-frontend  # Leptos CSR deck, built by trunk
```

### The dependency rule

```
agent-core  <-  adapters  <-  agent-runtime  <-  agent-server
     ^
     └── agent-frontend (shared wire types only)
```

`agent-core` defines the port traits (`ShortTermMemory`, `LongTermMemory`,
`Retriever`, `ObjectPort`, `StructuredStore`). Each adapter crate implements
one against a real backend. The runtime depends on the traits, so a backend is
swapped without touching it. The frontend depends on `agent-core` alone and
compiles the same request and response types as the server.

## The stack

| Role | Choice | Crate here |
|---|---|---|
| Agent framework | Rig 0.47 | `agent-runtime` |
| Local models | Ollama (default), any Rig provider | `agent-runtime` |
| Tools | Rig `Tool` trait | `agent-tools` |
| Tool catalog | MCP over streamable HTTP (`rmcp`) | `agent-mcp` |
| Short-term and long-term memory | TiKV, raw API with TTL | `agent-memory` |
| Structured data | ScyllaDB, Postgres | `agent-data` |
| Retrieval | Qdrant | `agent-rag` |
| Objects | RustFS (S3 API), Arrow and Parquet | `agent-objects` |
| Agent-to-agent | A2A 1.0 agent card, JSON-RPC binding | `agent-a2a` |
| Internal RPC | Cap'n Proto (schema in `schemas/`) | `agent-tools` port |
| Server | Axum | `agent-server` |
| Deck | Leptos CSR, trunk | `agent-frontend` |

"Rust-native" here means the agent and every client driver are Rust. TiKV,
Qdrant and RustFS are Rust servers; ScyllaDB (C++) and Postgres (C) are not.
TiKV's own wire protocol is gRPC, which stays inside its driver.

## Skills are typed, not prose

A skill is a TOML file:

```toml
id = "triage"
title = "Triage"
description = "Classify an incoming request and decide whether to answer it or hand it off."
instructions = "..."
tools = ["clock_now"]

[limits]
max_turns = 4
max_tool_calls = 4
```

It goes through three stages, and each can fail the boot with the file name
and the rule that broke:

1. **Parse** into `SkillSpec`. Unknown keys are an error, so a misspelled key
   is never silently ignored.
2. **Validate** with `TryFrom<SkillSpec> for Skill`: identifiers, non-empty
   text, limits within range, no duplicate tools. A `Skill` value can only
   exist if this passed.
3. **Bind** in `agent-runtime`: every tool a skill names must be registered,
   locally or through MCP, or the process stops.

The agent card is built the same way (`CardSpec` -> `TryFrom` -> `AgentCard`)
and lists exactly the skills that loaded.

## Quick start

```
make dev
```

This starts the server on `:8080` and the deck with hot reload on `:8081`.
The first run installs `trunk` and the wasm target if they are missing.

With no settings the agent uses a local Ollama daemon and the `qwen3` model.
Copy `dot.env.template` to `.env` to change the model or connect backends;
the server loads `.env` at boot and the process environment wins over it.

| Verb | Does |
|---|---|
| `make dev` | server (debug) + deck with hot reload; one Ctrl-C stops both |
| `make serve` | full release build, then the same pair |
| `make build` | release build: server binary + deck |
| `make ui` | the deck alone |
| `make check` / `test` / `fmt` / `clippy` | the usual |
| `make touch` | restamp source mtimes (run by `build`) |
| `make deploy` | deploy to fly.io with `deploy/fly.toml` |

### API

| Route | Purpose |
|---|---|
| `GET /healthz` | liveness |
| `GET /api/status` | agent, skills, tools, backends |
| `POST /api/chat` | `{ "session": "...", "message": "..." }` |
| `GET /.well-known/agent-card.json` | A2A agent card |
| `POST /a2a` | A2A JSON-RPC endpoint (methods answer "not supported yet") |

## The same project in Python

For comparison, this is how the same agent is usually laid out in a Python
codebase. PyTorch sits where a local model is served or fine-tuned, and
PyTorch Ignite drives the fine-tuning and evaluation loops; an agent
framework does the orchestration.

```
agentius-py/
├── pyproject.toml            # dependencies and tool config
├── Makefile
├── containers/
├── deploy/
├── skills/
│   ├── triage/SKILL.md       # prose instructions with a YAML header
│   └── service-desk/SKILL.md
├── agent_card.json
├── web/                      # TypeScript/React UI, separate toolchain
└── src/agentius/
    ├── core/                 # pydantic models, Protocol classes
    ├── skills/               # reads SKILL.md, parses the header
    ├── tools/                # @tool-decorated functions
    ├── mcp/                  # MCP Python SDK client
    ├── memory/               # short-term and long-term clients
    ├── data/                 # scylla-driver, asyncpg
    ├── rag/                  # qdrant-client, sentence-transformers (PyTorch)
    ├── objects/              # boto3 + pyarrow
    ├── a2a/                  # a2a-sdk
    ├── runtime/              # agent graph; local model on PyTorch + transformers
    ├── server/               # FastAPI + uvicorn
    └── training/             # PyTorch Ignite: fine-tune and evaluate the local model
        ├── engine.py         # Engine(train_step), Engine(eval_step)
        ├── handlers.py       # checkpointing, early stopping, logging
        └── data.py           # Dataset / DataLoader
```

| Concern | Python project | This repository |
|---|---|---|
| Skill definition | `SKILL.md`: free text, read at run time | `skills/*.toml` -> `SkillSpec` -> `Skill`, rejected at boot if wrong |
| Tool name and schema | decorator and docstring, checked when called | `#[tool_meta]` and `Tool::Args`, checked when compiled |
| Layer boundaries | convention between packages | crate boundaries; Cargo refuses a wrong dependency |
| Backend swap | duck typing, `Protocol` | port traits in `agent-core` |
| Client and server types | two definitions (pydantic + TypeScript) | one definition in `agent-core`, compiled by both |
| Local model | PyTorch + transformers in-process | Rig provider to a local daemon (Ollama) |
| Fine-tuning loop | PyTorch Ignite `Engine` | out of scope here; see `agentius-dnn-rl-rs` for the Burn training stack |
| Packaging | interpreter + virtualenv + wheels | one static binary plus the deck's static files |

## What was verified

Built and checked on Linux with Rust 1.97.0. Rig 0.47 declares 1.97.1 as its
minimum, so the version gate was bypassed here (`--ignore-rust-version`); on
1.97.1 or newer no flag is needed.

- `cargo check`, `cargo clippy -D warnings` and `cargo test` pass for the workspace.
- The server binary was built and run: health, status, agent card, A2A and
  chat routes were exercised (chat against a missing model returns a typed
  502, as intended).
- `schemas/agent.capnp` parses with the Cap'n Proto compiler library.

Not verified here, because the tools or services were not available:

- The deck's wasm build (`trunk build`). It was type-checked for the host target only.
- The container build and the fly.io deploy.
- Live connections to TiKV, ScyllaDB, Postgres, Qdrant, RustFS, an MCP server
  and Ollama. The adapters compile against the real drivers; their in-process
  twins are what the tests exercise.

## Conventions

- No `unwrap`, `expect` or `panic!` outside tests; `unsafe` is forbidden. Both
  are enforced by workspace lints.
- One `thiserror` enum per crate; `anyhow` only in the binary.
- Dotfiles ship as `dot.gitignore`, `dot.env.template` and
  `containers/dot.containerignore`; rename them after copying.

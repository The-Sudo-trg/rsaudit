# rsaudit

## Setup (Linux or macOS with Docker and Rust)
    cargo install cargo-audit --locked
    docker build -t rsaudit-sandbox .
    export ANTHROPIC_API_KEY=...

Free local model instead (Ollama, a tool-capable model):

    export LLM_URL=http://localhost:11434 LLM_MODEL=qwen3-coder

## Use
    cargo run -- scan sample     # scanners only, no LLM
    cargo run -- audit sample    # triage + proof tests -> report.md
    cargo run -- fix sample      # also propose patches, asks before applying
    sh eval/run.sh

With a cloud model, source code is sent to the API.
Audit only code you own or have permission to test.

## Limits
- cargo-fuzz is not wired in; proofs are ordinary tests.
- Single-crate or self-contained workspaces only.
- find_callers is a text search.
- Docker is not a perfect boundary; use a throwaway VM for truly hostile code.

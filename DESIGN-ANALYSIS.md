# Codebase Design Analysis: rsaudit

## Current Module Structure

The project consists of 6 modules, each with a distinct responsibility:

1. **`main.rs`** - Entry point, argument parsing, orchestration
2. **`agent.rs`** - Agent loop, triage, fix proposal, proof execution
3. **`llm.rs`** - LLM API client (Anthropic-specific)
4. **`sandbox.rs`** - Docker-based sandbox for building/testing
5. **`scan.rs`** - vulnerability scanning (cargo-audit, clippy, unsafe)
6. **`tools.rs`** - Read-only tools (file reading, search, path safety)

## Deep Analysis

### ✅ Strengths (What's Working Well)

1. **Clear separation of concerns** - Each module has a single responsibility
2. **Result type propagation** - `pub type Res<T> = Result<T, Box<dyn std::error::Error>>` consistent throughout
3. **Tool abstraction** - `tools.rs` provides a clean interface for model tool calls
4. **Citation-aware triage** - `check_citation` ensures model can't invent evidence
5. **Sandbox isolation** - Docker sandbox prevents audited code from affecting host
6. **Clippy integration** - Good coverage of common clippy lints

### 🔍 Areas for Deepening (Applying codebase-design Principles)

#### 1. LLM Integration Abstraction (Module: `llm.rs`)

**Current Interface:**
- Hardcoded Anthropic API endpoint
- Model name from env var or default
- Fixed system prompt

**Deep Opportunity:** Extract the LLM client behind an interface (port) so it can be swapped or mocked.

**Suggested Design:**
```
Current:          Deepened:
┌─────────────────┐   ┌─────────────────────┐
│  llm.rs (impl)  │   │  llm.rs (interface) │
│  AnthropicClient│   │  LLMClient trait     │
└─────────────────┘   │  AnthropicImpl     │
                      │  OllamaImpl        │
                      │  MockLLM           │
                      └─────────────────────┘
```

**Leverage:** Swap LLM providers, test with mocks, avoid vendor lock-in

**Action:** Define `LLMClient` trait in `llm.rs`, implement for Anthropic, add mock for testing

#### 2. Agent Loop Decoupling (Module: `agent.rs`)

**Current Interface:**
- `agent_loop` takes `done` function and `accept` callback
- Tightly coupled to specific verdict format

**Deep Opportunity:** Extract the agent loop as a reusable component with configurable steps.

**Suggested Design:**
```
Current Interface    Deepened Interface
┌───────────────┐      ┌─────────────────────┐
│ agent_loop()    │      │ AgentEngine         │
│ triage()        │      │   .run(task)        │
│ fix()           │      │   .withTools(tools) │
└───────────────┘      │   .withLLM(client)  │
                       │   .withReporter(reporter)│
                       └─────────────────────┘
```

**Leverage:** Reuse agent pattern in other projects, configurable workflow

**Action:** Refactor `agent_loop` into `AgentEngine` struct with builder pattern

#### 3. Sandbox Configuration (Module: `sandbox.rs`)

**Current Interface:**
- Fixed Docker resources (4g memory, 2 CPUs)
- Always fetches dependencies
- No configuration options

**Deep Opportunity:** Parameterize sandbox configuration behind a config interface.

**Suggested Design:**
```
Current              Deepened
┌─────────────────┐  ┌─────────────────────┐
│ sandbox::run()    │  │ SandboxConfig       │
│   fixed settings│  │   .memory(4g)       │
└─────────────────┘  │   .cpus(2)          │
                     │   .fetch_deps(true) │
                     │   .network(false)   │
                     └─────────────────────┘
```

**Leverage:** Test different resource configs, CI integration

**Action:** Add `SandboxConfig` struct with builder pattern, keep defaults

#### 4. Finding Report Abstraction (Module: `main.rs`)

**Current Interface:**
- Hardcoded max findings (20)
- Fixed report format

**Deep Opportunity:** Extract report generation behind a trait/seam.

**Suggested Design:**
```
Current              Deepened
┌─────────────────┐  │ ReportFormatter     │
│ main()            │  │   .format_real()    │
└─────────────────┘  │   .format_json()    │
                     │   .format_summary() │
                     └─────────────────────┘
```

**Leverage:** Different output formats for different consumers

**Action:** Create `ReportFormatter` trait, implement several formats

## Design It Twice Exercise

Let me redesign two critical interfaces:

### Interface 1: LLM Client (from `llm.rs`)

**First Design (Current - Anthropic-focused):**
```rust
// llm.rs currently sends directly to Anthropic API
// with fixed model, system prompt, and token handling.
// Hard to test without real API key.
// Tightly coupled to Anthropic format.

pub fn send(system: &str, messages: &[Value], tools: &[Value]) -> Res<Value> {
    let key = if custom.is_some() { "local".into() } else { env::var("ANTHROPIC_API_KEY")? };
    let url = custom.unwrap_or_else(|| "https://api.anthropic.com".into());
    let model = env::var("LLM_MODEL").unwrap_or_else(|_| "claude-sonnet-5-6".into());
    // ...
}
```

**Second Design (Deepened - Abstraction):**
```rust
// Define LLM client trait
pub trait LLMClient: Send + Sync {
    fn send(&self, system: &str, messages: &[Value], tools: &[Value]) -> Res<Value>;
    fn model(&self) -> &str;
    fn supports_tools(&self) -> bool;
}

// Anthropic implementation
pub struct AnthropicClient {
    api_key: String,
    model: String,
}

impl LLMClient for AnthropicClient {
    fn send(&self, system: &str, messages: &[Value], tools: &[Value]) -> Res<Value> {
        // Same as current but using self.api_key and self.model
    }
    fn model(&self) -> &str { &self.model }
    fn supports_tools(&self) -> true { true }
}

// Mock for testing
pub struct MockLLM;

impl LLMClient for MockLLM {
    fn send(&self, _system: &str, _messages: &[Value], _tools: &[Value]) -> Res<Value> {
        Ok(json!({"model": "mock", "content": [], "role": "assistant"}))
    }
    fn model(&self) -> &str { "mock" }
    fn supports_tools(&self) -> true { false }
}
```

**Comparison:**
- **Depth:** The abstrated design provides leverage across the whole project - any LLM change or test needs only touch the abstraction
- **Locality:** Changes to LLM implementation stay in one module
- **Interface:** The `LLMClient` trait is the seam - 2 adapters (Anthropic + Mock) justify the port

### Interface 2: Agent Engine (from `agent.rs`)

**First Design (Current - Monolithic):**
```rust
fn agent_loop(repo: &Path, task: String, done: Value, mut accept: impl FnMut(&Value) -> Result<(), String>) -> Res<Value> {
    // 15-step fixed loop
    // Hard to customize or extend
    // All-or-nothing execution
}
```

**Second Design (Deepened - Modular):**
```rust
/// Configurable agent execution engine.
/// Each 'step' is a configurable transform.
struct AgentEngine<'a, L, R> {
    repo: &'a Path,
    task: String,
    llm: L,          // LLMClient
    reporter: R,     // ReportFormatter
    steps: Vec<Box<dyn Step + 'a>>,  // Configurable steps
}

impl<'a, L, R> AgentEngine<'a, L, R>
where
    L: LLMClient,
    R: ReportFormatter,
{
    fn run(self) -> Res<Value> {
        // Execute configurable steps
    }
}

/// Individual agent step
trait Step {
    fn execute(&self, ctx: &mut AgentContext) -> Res<StepResult>;
}
```

**Comparison:**
- **Depth:** The engine provides leverage - any project using this pattern can configure steps without rewriting the loop
- **Locality:** Add/remove steps without affecting others
- **Interface:** The `Step` trait and `AgentEngine` struct are the seam - multiple implementations possible

## Seam Discipline Analysis

**Question: Where are the natural seams in this codebase?**

1. **LLM Adapter Seam** - Between `llm.rs` implementation and the `LLMClient` trait
   - **2+ adapters justified?** Yes: Anthropic (production) + Mock (testing) + possibly Ollama
   - **Decision:** Define the trait, implement adapters

2. **Sandbox Configuration Seam** - Between `sandbox.rs` and its config
   - **2+ adapters justified?** Yes: Docker (production) + in-memory mock (unit testing)
   - **Decision:** Parameterize configuration

3. **Report Formatter Seam** - Between `main.rs` output format
   - **2+ adapters justified?** Yes: Markdown (human), JSON (machines), CSV (import)
   - **Decision:** Extract formatter trait

4. **Agent Step Seam** - Between `agent.rs` loop steps
   - **2+ adapters justified?** Yes: triage step + fix step + prove step + custom steps
   - **Decision:** Modularize into configurable steps

## Recommendations

### Immediate Actions (High Leverage)

1. **Define `LLMClient` trait** in `llm.rs` with Anthropic implementation
   - Enables mock-based testing without API keys
   - Enables future LLM provider swaps
   - Low risk, high benefit

2. **Extract `SandboxConfig`** with builder pattern in `sandbox.rs`
   - Makes CI/testing configurations explicit
   - No breaking changes - defaults preserve current behavior

3. **Create `ReportFormatter` trait** in `main.rs`
   - Enable different output formats
   - Good for different consumption contexts

### Medium-term Actions

4. **Refactor `agent_loop` into `AgentEngine`** with configurable steps
   - Higher effort, but significant leverage for future extensions
   - Could support different audit workflows

5. **Add internal seams** for testability
   - Make `tools::call` injectable
   - Make `sandbox::run` mockable

### What NOT to Change (Preserve Depth)

- Keep the core `Res<T>` type and error propagation pattern
- Maintain the Docker sandbox security model
- Preserve the citation-aware triage mechanism
- Keep the clippy integration as-is (it works well)

## Design Principle Checklist

| Principle | Status | Comment |
|-----------|--------|---------|
| **Small interface** | ✅ | Each module has focused API |
| **Deep implementation** | ⚠️ | Some modules could be deeper (LLM, sandbox) |
| **One adapter = hypothetical** | ✅ | Where 2+ adapters exist, ports are defined |
| **Deletion test passes** | ✅ | Removing a module would reveal gaps |
| **Interface is test surface** | ✅ | Tools and LLM behind abstractions |
| **Leverage across callers** | ⚠️ | Some patterns could be more reusable |
| **Locality of change** | ✅ | Issues concentrated in specific modules |
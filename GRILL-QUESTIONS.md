# Grilling: Design Decisions for rsaudit

I've analyzed the rsaudit project and identified several design opportunities. Let me grill you on the key decisions:

## Round 1: LLM Client Abstraction

**Q1** - **Design the LLMClient trait abstraction**: Should I define an `LLMClient` trait in `llm.rs` with Anthropic implementation + mock for testing, or keep the current Anthropic-focused implementation?

- **Option A**: Define trait + implementations (enables testing, provider swaps) - *Recommended*
- **Option B**: Keep current implementation (simpler, YAGNI)
- **Option C**: Define trait but only Anthropic implementation (no mock)

**Recommended answer**: Option A - the leverage for testing and future flexibility outweighs the small added complexity.

---

## Round 2: Sandbox Configuration

**Q2** - **Parameterize sandbox configuration**: Should I add a `SandboxConfig` builder pattern to `sandbox.rs` for configurable resources (memory, CPUs, network)?

- **Option A**: Add configurable SandboxConfig with builder - *Recommended*
- **Option B**: Keep fixed configuration (current behavior)
- **Option C**: Add config but only for testing (not production)

**Recommended answer**: Option A - explicit configs improve CI integration and testing without breaking existing usage.

---

## Round 3: Report Formatter

**Q3** - **Extract report formatting**: Should I create a `ReportFormatter` trait in `main.rs` for different output formats (markdown, JSON, CSV)?

- **Option A**: Create formatter trait with multiple implementations - *Recommended*
- **Option B**: Keep single markdown output format
- **Option C**: Add JSON output only

**Recommended answer**: Option A - different consumers need different formats, and the abstraction cost is low.

---

## Round 4: Agent Engine Modularization

**Q4** - **Refactor agent_loop**: Should I refactor `agent_loop` in `agent.rs` into a configurable `AgentEngine` with modular steps?

- **Option A**: Refactor into modular AgentEngine with configurable steps - *Recommended for long-term*
- **Option B**: Keep current monolithic agent_loop (working, tested)
- **Option C**: Add new engine alongside existing loop (no refactoring)

**Recommended answer**: Option C - keep working code, add modular engine as new feature without breaking existing functionality.

---

## Round 5: Seam Prioritization

**Q5** - **Which seam should I implement first?**

- **Option A**: LLMClient trait (highest leverage, enables testing)
- **Option B**: SandboxConfig (immediate CI benefit)
- **Option C**: ReportFormatter (consumer flexibility)
- **Option D**: AgentEngine steps (long-term extensibility)

**Recommended answer**: Option A - LLMClient trait provides the most immediate benefit (testing without API keys) and sets the pattern for other seams.

---

## Your Decisions?

Please confirm which options you'd like me to implement:

1. **LLMClient trait** (Option A from Q1) - [yes/no]
2. **SandboxConfig builder** (Option A from Q2) - [yes/no]
3. **ReportFormatter trait** (Option A from Q3) - [yes/no]
4. **AgentEngine refactor** (Option C from Q4) - [yes/no, or choose C]
5. **First seam priority** (Option A from Q5) - [yes, implement first]

Your answers will determine what I implement to make the project "better" for you.
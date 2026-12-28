//! Messages API client. Works with Anthropic, or Ollama via LLM_URL.
//! Now supports abstraction via LLMClient trait for testability and provider swapping.

use crate::Res;
use serde_json::{json, Value};
use std::{env, time::Duration};

/// Trait abstracting an LLM client, enabling testability and provider swapping.
///
/// Implementations:
/// - `AnthropicClient`: Real Anthropic API integration
/// - `MockLLM`: In-memory mock for unit testing (no API key needed)
pub trait LLMClient: Send + Sync {
    /// Send a message to the LLM and get a response.
    fn send(&self, system: &str, messages: &[Value], tools: &[Value]) -> Res<Value>;

    /// Return the model name being used.
    fn model(&self) -> &str;

    /// Whether the client supports tool usage.
    fn supports_tools(&self) -> bool {
        true
    }
}

/// Real Anthropic API client implementation.
/// 
/// Uses ANTHROPIC_API_KEY environment variable (or local mock key if LLM_URL is set).
pub struct AnthropicClient {
    /// API key for authentication. "local" if LLM_URL is set (for testing).
    api_key: String,
    /// Model name to use for completions.
    model: String,
}

impl AnthropicClient {
    /// Create a new AnthropicClient, reading config from environment.
    pub fn new() -> Self {
        let custom = env::var("LLM_URL").ok();
        let key = if custom.is_some() {
            "local".into()
        } else {
            env::var("ANTHROPIC_API_KEY").unwrap_or_else(|_| "local".into())
        };
        let model = env::var("LLM_MODEL").unwrap_or_else(|_| "claude-sonnet-5-6".into());
        Self { api_key: key, model }
    }
}

impl LLMClient for AnthropicClient {
    fn send(&self, system: &str, messages: &[Value], tools: &[Value]) -> Res<Value> {
        let url = if self.api_key == "local" {
            env::var("LLM_URL").unwrap_or_else(|_| "https://api.anthropic.com".into())
        } else {
            "https://api.anthropic.com".into()
        };
        let key = if self.api_key == "local" { "local".into() } else { self.api_key.clone() };
        let body = json!({"model": self.model, "max_tokens": 8000, "system": system,
            "messages": messages, "tools": tools});
        let res = ureq::post(&format!("{url}/v1/messages"))
            .set("x-api-key", &key)
            .set("anthropic-version", "2023-06-01")
            .timeout(std::time::Duration::from_secs(300))
            .send_json(body);
        match res {
            Ok(r) => Ok(r.into_json()?),
            Err(ureq::Error::Status(c, r)) => Err(format!("API {c}: {}", r.into_string()?).into()),
            Err(e) => Err(e.into()),
        }
    }

    fn model(&self) -> &str { &self.model }
}

/// Mock LLM client for unit testing, returns canned responses without API keys.
#[derive(Clone)]
pub struct MockLLM;

/// Convenience function: send a message using the Anthropic client.
/// Uses ANTHROPIC_API_KEY from environment (or "local" if LLM_URL is set).
pub fn send(system: &str, messages: &[Value], tools: &[Value]) -> Res<Value> {
    let client = AnthropicClient::new();
    client.send(system, messages, tools)
}

impl LLMClient for MockLLM {
    fn send(&self, _system: &str, _messages: &[Value], _tools: &[Value]) -> Res<Value> {
        Ok(json!({
            "model": "mock",
            "content": [],
            "role": "assistant"
        }))
    }

    fn model(&self) -> &str { "mock" }
}
//! Model construction, per provider.

use rig::DynModel;
use rig::operation::{Completion, Embedding};
use rig::providers::anthropic::Anthropic;
use rig::providers::ollama::Ollama;
use rig::providers::openai::OpenAI;

use crate::{Provider, RuntimeConfig, RuntimeError};

fn provider_error(provider: Provider, error: impl std::fmt::Display) -> RuntimeError {
    RuntimeError::Provider {
        provider: provider.as_str(),
        reason: error.to_string(),
    }
}

/// The completion model named by `config`.
///
/// Building a model only reads settings; nothing is sent until the first
/// prompt, so a local daemon that is still starting does not fail the boot.
pub(crate) fn completion_model(
    config: &RuntimeConfig,
) -> Result<DynModel<Completion>, RuntimeError> {
    let provider = config.provider;
    let model = config.model.as_str();
    Ok(match provider {
        Provider::Ollama => Ollama::from_env()
            .map_err(|error| provider_error(provider, error))?
            .completion(model)
            .into(),
        Provider::Anthropic => Anthropic::from_env()
            .map_err(|error| provider_error(provider, error))?
            .completion(model)
            .into(),
        Provider::OpenAi => OpenAI::from_env()
            .map_err(|error| provider_error(provider, error))?
            .completion(model)
            .into(),
    })
}

/// A local embedding model served by Ollama, for the retrieval index.
pub fn embedding_model(
    model: &str,
    dimensions: usize,
) -> Result<DynModel<Embedding>, RuntimeError> {
    Ok(Ollama::from_env()
        .map_err(|error| provider_error(Provider::Ollama, error))?
        .embedding(model, Some(dimensions))
        .into())
}

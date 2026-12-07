//! Read-only assistant config bridge.
//!
//! `crates/runtime-host-desktop/src/assistant_adapters.rs` owns the desktop
//! implementations. The web host only serves `app__llm_endpoint_list`, so it
//! needs the config port and a client factory that never produces a client.

use std::sync::Arc;

use serde_json::Value;
use vrcx_0_application_core::ConfigStore;
use vrcx_0_assistant::{
    AssistantConfigPort, AssistantLlmClientFactoryPort, AssistantLlmClientInput,
    AssistantLlmClientPort, AssistantLlmError, AssistantPortError, AssistantPortResult,
};

fn config_port_error(error: vrcx_0_application_core::Error) -> AssistantPortError {
    AssistantPortError::Custom(error.to_string())
}

pub(crate) struct WebAssistantConfigAdapter {
    config: Arc<dyn ConfigStore>,
}

impl WebAssistantConfigAdapter {
    pub(crate) fn new(config: Arc<dyn ConfigStore>) -> Self {
        Self { config }
    }
}

impl AssistantConfigPort for WebAssistantConfigAdapter {
    fn get_bool(&self, key: &str, default: bool) -> AssistantPortResult<bool> {
        self.config
            .get_bool(key, default)
            .map_err(config_port_error)
    }

    fn set_bool(&self, key: &str, value: bool) -> AssistantPortResult<()> {
        self.config.set_bool(key, value).map_err(config_port_error)
    }

    fn get_string(&self, key: &str, default: &str) -> AssistantPortResult<String> {
        self.config
            .get_string(key, default)
            .map_err(config_port_error)
    }

    fn set_string(&self, key: &str, value: &str) -> AssistantPortResult<()> {
        self.config
            .set_string(key, value)
            .map_err(config_port_error)
    }

    fn get_json(&self, key: &str, default: Value) -> AssistantPortResult<Value> {
        self.config
            .get_json(key, default)
            .map_err(config_port_error)
    }

    fn set_json(&self, key: &str, value: &Value) -> AssistantPortResult<()> {
        self.config.set_json(key, value).map_err(config_port_error)
    }
}

/// `EndpointStore::list` never creates a client, so this factory refuses
/// every request instead of pulling in the desktop LLM transport.
pub(crate) struct UnavailableAssistantLlmClientFactory;

impl AssistantLlmClientFactoryPort for UnavailableAssistantLlmClientFactory {
    fn create(
        &self,
        _input: AssistantLlmClientInput,
    ) -> Result<Arc<dyn AssistantLlmClientPort>, AssistantLlmError> {
        Err(AssistantLlmError::NotConfigured)
    }
}

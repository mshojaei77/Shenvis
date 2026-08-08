//! Plugin manifest (F-PRIV-260+). Plugins declare permissions explicitly;
//! nothing is granted implicitly.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PluginManifest {
    pub id: String,
    pub version: String,
    pub name: String,
    /// Executable launched by the supervisor (sidecar path or command).
    pub executable: String,
    /// Declared permission surface — empty means text-only transforms.
    #[serde(default)]
    pub permissions: Vec<String>,
    /// Transport: jsonrpc-stdio (default) or jsonrpc-tcp.
    #[serde(default)]
    pub transport: Transport,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Default, PartialEq)]
#[serde(rename_all = "kebab-case")]
pub enum Transport {
    #[default]
    JsonRpcStdio,
    JsonRpcTcp,
}

/// Supervision policy: bounded restarts, then disable (TODO 116).
#[derive(Debug, Clone, Copy)]
pub struct SupervisionPolicy {
    pub max_restarts: u32,
    pub restart_backoff_ms: u64,
}

impl Default for SupervisionPolicy {
    fn default() -> Self {
        Self {
            max_restarts: 3,
            restart_backoff_ms: 1000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn manifest_roundtrip() {
        let m = PluginManifest {
            id: "fa-snippet-pack".into(),
            version: "0.1.0".into(),
            name: "Persian snippet pack".into(),
            executable: "atlasstudio-plugin-fa-snippets".into(),
            permissions: vec!["snippets.read".into()],
            transport: Transport::JsonRpcStdio,
        };
        let json = serde_json::to_string(&m).unwrap();
        let back: PluginManifest = serde_json::from_str(&json).unwrap();
        assert_eq!(back, m);
    }

    #[test]
    fn default_transport_is_stdio() {
        let m: PluginManifest =
            serde_json::from_str(r#"{"id":"x","version":"1","name":"x","executable":"x"}"#)
                .unwrap();
        assert_eq!(m.transport, Transport::JsonRpcStdio);
        assert!(m.permissions.is_empty());
    }
}

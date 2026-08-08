//! AtlasStudio plugins crate (F-PRIV-260+): supervised out-of-process JSON-RPC plugins.
//! This slice defines the manifest schema, the JSON-RPC 2.0 wire types, and
//! the supervision policy (bounded restart, explicit permission surface).

pub mod manifest;
pub mod rpc;

pub use manifest::PluginManifest;
pub use rpc::{RpcRequest, RpcResponse};

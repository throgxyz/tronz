//! The protobuf surface the gRPC transport speaks.
//!
//! `tron-rpc-types` owns the schema, protobuf messages, and the conversions to
//! the domain types re-exported in [`crate::types`]. The gRPC clients in this
//! crate use the messages from [`tronz_rpc_types::proto`].

pub(crate) use tronz_rpc_types::proto::*;

/// The generated gRPC clients.
///
/// `cargo codegen` maps the `protocol` package to the message definitions in
/// `tron-rpc-types`.
#[allow(dead_code, unused_imports, clippy::all, clippy::pedantic)]
mod services {
    include!("../generated/services.rs");
}

pub(crate) use services::{
    database_client, wallet_client, wallet_extension_client, wallet_solidity_client,
};

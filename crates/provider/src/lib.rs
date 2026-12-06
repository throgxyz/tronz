#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]
#![cfg_attr(not(test), warn(unused_crate_dependencies))]
#![cfg_attr(docsrs, feature(doc_cfg))]

#[macro_use]
extern crate tracing;

pub mod builders;
pub mod ext;
pub mod fillers;
pub mod layers;
pub mod transport;
mod type_aliases;

/// TRON domain types re-exported from [`tron-rpc-types`].
///
/// [`tron-rpc-types`]: tronz_rpc_types
pub mod types {
    pub use tronz_rpc_types::{ResponseError, types::*};
}

mod contract_forward;
mod error;
pub use error::{
    ProviderError, Result, RpcError, RpcStatusCode, TransportErrorKind, TransportResult,
};
/// Primitive types named by [`impl_contract_read_forward`]. Not a public API.
#[doc(hidden)]
pub use tronz_primitives as __primitives;
/// Backward-compatible alias — prefer [`ProviderError`] in new code.
pub type Error = ProviderError;

mod provider;
pub use ext::{GovernanceApi, Trc10Api, WitnessApi};
pub use fillers::{HasSigner, WalletFiller};
pub use layers::{ProviderLayer, Stack};
pub use provider::{
    ContractError, ContractReadProvider, ContractWriteProvider, DynProvider, FilledProvider,
    PendingContractTx, PendingTransaction, PendingTransactionError, ProviderBuilder,
    ResourcePreflight, RootProvider, SolidityProvider, SolidityProviderBuilder, TronProvider,
};
pub use transport::{DynSolidityTransport, DynTransport, SolidityTransport, TronTransport};
pub use type_aliases::*;
pub use types::{
    AccountNet, ChainProperties, NodeAddress, NodeInfo, ProposalInfo, ProposalState, SignWeight,
};

pub(crate) mod proto;

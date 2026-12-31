#![doc = include_str!("../README.md")]
#![cfg_attr(not(test), warn(unused_crate_dependencies))]
// The workspace README is only available in a source checkout.
#![cfg_attr(
    all(
        doctest,
        tronz_workspace_docs,
        feature = "contract",
        feature = "signer-mnemonic",
        feature = "signer-keystore"
    ),
    doc = include_str!("../../../README.md")
)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

#[doc(no_inline)]
pub use primitives::{
    Address, B256, Bytes, RecoverableSignature, ResourceCode, Trc10Amount, Trx, TxId, U256,
    format_trx, hash_message, parse_trx, recover_message_address, verify_message,
};
/// TRON addresses, amounts, resource codes, and signatures from `tron-primitives`.
#[doc(inline)]
pub use tronz_primitives as primitives;

/// Native TRON smart-contract ABI metadata re-exported from `tron-abi`.
pub mod abi {
    #[doc(inline)]
    pub use tronz_abi::*;
}

#[doc(no_inline)]
pub use tronz_abi::{
    TronAbi, TronAbiEntry, TronAbiEntryType, TronAbiParam, TronAbiStateMutability,
};

/// Shared RPC models and protobuf messages from `tron-rpc-types`.
///
/// Use [`providers::types`] for the domain types returned by provider methods.
pub mod rpc {
    /// TRON domain types and their protobuf representations from `tron-rpc-types`.
    #[doc(inline)]
    pub use tronz_rpc_types as types;
}

#[doc(no_inline)]
pub use tronz_rpc_types::estimate_bandwidth_from_raw_data_hex;

/// Signing and wallet APIs re-exported from `tron-signer`.
///
/// The `signer-aws` feature also exposes the AWS KMS adapter in `signers::aws`.
pub mod signers {
    /// AWS KMS signing adapter and its re-exported KMS client SDK.
    #[cfg(feature = "signer-aws")]
    #[doc(inline)]
    pub use tron_signer_aws as aws;
    #[doc(inline)]
    pub use tronz_signer::*;
}

#[cfg(feature = "signer-aws")]
#[doc(no_inline)]
pub use tron_signer_aws::AwsSigner;
#[cfg(feature = "signer-keystore")]
#[doc(no_inline)]
pub use tronz_signer::KeystoreFile;
#[cfg(feature = "signer-mnemonic")]
#[doc(no_inline)]
pub use tronz_signer::MnemonicBuilder;
#[cfg(feature = "signer-mnemonic")]
#[doc(no_inline)]
pub use tronz_signer::coins_bip39;
#[doc(no_inline)]
pub use tronz_signer::{LocalSigner, TronNetworkWallet, TronSigner, TronSignerSync, TronWallet};

/// gRPC providers, operation builders, and provider extension traits.
///
/// Start with [`ProviderBuilder`] for a FullNode or [`SolidityProvider`] for
/// solidified reads. Use `tronvia` for node HTTP and TronGrid indexer APIs.
pub mod providers {
    #[doc(inline)]
    pub use tron_provider::*;
}

#[doc(no_inline)]
pub use tron_provider::{
    ContractError, ContractReadProvider, ContractWriteProvider, PendingContractTx, ProviderBuilder,
    ResourcePreflight, SolidityProvider, SolidityProviderBuilder, TronProvider,
};

/// Low-level gRPC transports and endpoint constants.
pub mod transports {
    #[doc(inline)]
    pub use tron_provider::transport::*;
}

#[doc(no_inline)]
pub use tron_provider::transport::grpc::{
    TRONGRID_MAINNET, TRONGRID_MAINNET_SOLIDITY, TRONGRID_NILE, TRONGRID_NILE_SOLIDITY,
};

/// TRC20 / TRC721 contract bindings and provider-bound instances.
#[cfg(feature = "contract")]
pub mod contract {
    #[doc(hidden)]
    pub use tronz_contract::tron_sol as __tron_sol;
    #[doc(inline)]
    pub use tronz_contract::*;

    pub use crate::tron_sol;
}

/// Generates TRON bindings from inline Solidity or a JSON ABI.
///
/// The generated code uses [`contract`] by default, including when the SDK
/// dependency is renamed. Use `#[tron_sol(runtime_crate = ...)]` to override the
/// runtime path.
#[cfg(feature = "contract")]
#[macro_export]
macro_rules! tron_sol {
    ($($tokens:tt)*) => {
        $crate::contract::__tron_sol! {
            #![tron_sol(runtime_crate = $crate::contract)]
            $($tokens)*
        }
    };
}

#[cfg(feature = "contract")]
#[doc(no_inline)]
pub use tronz_contract::JsonAbi;

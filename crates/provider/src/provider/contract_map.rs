//! Map [`ProviderError`](crate::ProviderError) across the contract-trait boundary.
//!
//! The adapter preserves the transaction ID when a broadcast was not acknowledged.

use std::error::Error as _;

use tronz_contract::ContractError;

use crate::{ProviderError, TransportErrorKind};

/// Turn a provider failure into the contract crate's error.
pub(crate) fn to_contract_error(err: ProviderError) -> ContractError {
    if let ProviderError::Broadcast { tx_id, source } = err {
        return ContractError::BroadcastUnconfirmed { tx_id, source: Box::new(source) };
    }

    if err.is_local_usage_error() {
        let message = err.source().map(ToString::to_string).unwrap_or_else(|| err.to_string());
        if message.contains("no signer attached") {
            ContractError::no_signer()
        } else {
            ContractError::local_usage_str(&message)
        }
    } else {
        ContractError::from_transport(err.to_string())
    }
}

/// Turn a contract-trait failure back into a provider error.
///
/// Used where an existing [`crate::TronProvider`] helper, such as energy filling
/// or resource preflight, calls [`tronz_contract::ContractReadProvider`] and still
/// returns [`ProviderError`](crate::ProviderError).
pub(crate) fn provider_error_from_contract(err: ContractError) -> ProviderError {
    match err {
        ContractError::LocalUsage(message) => {
            if message.contains("no signer") {
                ProviderError::no_signer()
            } else {
                ProviderError::local_usage_str(&message)
            }
        }
        ContractError::Transport(message) => {
            ProviderError::transport(TransportErrorKind::custom_str(&message))
        }
        ContractError::BroadcastUnconfirmed { tx_id, source } => {
            let source = match source.downcast::<TransportErrorKind>() {
                Ok(source) => *source,
                Err(source) => TransportErrorKind::custom_str(&source.to_string()),
            };
            ProviderError::Broadcast { tx_id, source }
        }
        other => ProviderError::transport(TransportErrorKind::custom_str(&other.to_string())),
    }
}

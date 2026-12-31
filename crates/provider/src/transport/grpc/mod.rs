//! tonic-backed gRPC transports for TRON FullNode and SolidityNode services.

#[cfg(test)]
mod capture;
mod core;
mod fullnode;
mod middleware;
mod solidity;

use core::GrpcCore;
pub use core::{GrpcTransportConfig, RetryConfig};

pub use fullnode::{GrpcTransport, GrpcTransportBuilder};
pub use middleware::{GrpcCall, GrpcMiddleware, GrpcOutcome};
pub use solidity::{SolidityGrpcTransport, SolidityGrpcTransportBuilder};
use tronz_primitives::Trx;
use tronz_rpc_types::{codec, light_block};

use crate::{
    error::{RpcStatusCode, TransportErrorKind, TransportResult},
    proto,
    types::BlockInfo,
};

fn amount(sun: i64) -> TransportResult<Trx> {
    Trx::from_sun(sun).map_err(TransportErrorKind::malformed)
}

fn block_height(num: i64) -> TransportResult<proto::NumberMessage> {
    if num < 0 {
        return Err(TransportErrorKind::non_retryable_str("negative block height"));
    }
    Ok(proto::NumberMessage { num })
}

fn block_at_height(
    block: light_block::BlockSummaryProto,
    height: i64,
) -> TransportResult<Option<BlockInfo>> {
    let info = block.into_block_lookup(None)?;
    if info.as_ref().is_some_and(|block| block.number != height) {
        return Err(TransportErrorKind::malformed("node returned a different block height"));
    }
    Ok(info)
}

fn nonnegative_count(value: i64, method: &str) -> TransportResult<i64> {
    if value < 0 {
        return Err(TransportErrorKind::malformed(format!("{method} returned a negative value")));
    }
    Ok(value)
}

fn unsigned_response(value: i64, method: &str) -> TransportResult<u64> {
    Ok(nonnegative_count(value, method)? as u64)
}

fn block_receipts(
    entries: Vec<crate::proto::TransactionInfo>,
    block_num: i64,
    confirmation: crate::types::ReceiptConfirmation,
) -> TransportResult<Vec<crate::types::TransactionInfo>> {
    let mut seen = std::collections::HashSet::with_capacity(entries.len());
    entries
        .into_iter()
        .map(|entry| {
            let info = codec::transaction_info_from_proto(entry)?
                .ok_or_else(|| TransportErrorKind::malformed("empty receipt in block"))?;
            if info.block_number != block_num || info.block_number <= 0 {
                return Err(TransportErrorKind::malformed("receipt block number mismatch"));
            }
            if !seen.insert(info.tx_id) {
                return Err(TransportErrorKind::malformed(
                    "duplicate transaction receipt in block",
                ));
            }
            Ok(info.with_confirmation(confirmation))
        })
        .collect()
}

fn memo_fee(prices: &str) -> TransportResult<u64> {
    // Some nodes return a scalar instead of java-tron's timestamped history.
    if !prices.is_empty()
        && prices.bytes().all(|b| b.is_ascii_digit())
        && let Ok(fee) = prices.parse()
    {
        return Ok(fee);
    }
    crate::provider::latest_price(prices)
        .and_then(|value| u64::try_from(value).ok())
        .ok_or_else(|| TransportErrorKind::malformed("invalid memo fee history"))
}

/// Marks an HTTP status embedded in tonic's decode error.
const HTTP_STATUS_MARKER: &str = "while receiving response with status: ";

pub(super) fn map_status(status: tonic::Status) -> TransportErrorKind {
    if let Some(http) = http_status(status.message())
        && let Some(code) = map_http_status(http)
    {
        return TransportErrorKind::Rpc {
            code,
            message: format!("endpoint answered HTTP {http} instead of a gRPC response"),
        };
    }

    TransportErrorKind::Rpc { code: map_code(status.code()), message: status.message().to_owned() }
}

fn http_status(message: &str) -> Option<u16> {
    let rest = message.split_once(HTTP_STATUS_MARKER)?.1;
    rest.chars().take_while(|c| c.is_ascii_digit()).collect::<String>().parse().ok()
}

fn map_http_status(status: u16) -> Option<RpcStatusCode> {
    match status {
        401 => Some(RpcStatusCode::Unauthenticated),
        403 => Some(RpcStatusCode::PermissionDenied),
        429 => Some(RpcStatusCode::ResourceExhausted),
        502..=504 => Some(RpcStatusCode::Unavailable),
        _ => None,
    }
}
pub(super) fn map_connect(err: tonic::transport::Error) -> TransportErrorKind {
    TransportErrorKind::connect(err)
}
fn map_code(code: tonic::Code) -> RpcStatusCode {
    use tonic::Code;

    match code {
        Code::Cancelled => RpcStatusCode::Cancelled,
        Code::InvalidArgument => RpcStatusCode::InvalidArgument,
        Code::DeadlineExceeded => RpcStatusCode::DeadlineExceeded,
        Code::NotFound => RpcStatusCode::NotFound,
        Code::AlreadyExists => RpcStatusCode::AlreadyExists,
        Code::PermissionDenied => RpcStatusCode::PermissionDenied,
        Code::ResourceExhausted => RpcStatusCode::ResourceExhausted,
        Code::FailedPrecondition => RpcStatusCode::FailedPrecondition,
        Code::Aborted => RpcStatusCode::Aborted,
        Code::OutOfRange => RpcStatusCode::OutOfRange,
        Code::Unimplemented => RpcStatusCode::Unimplemented,
        Code::Internal => RpcStatusCode::Internal,
        Code::Unavailable => RpcStatusCode::Unavailable,
        Code::DataLoss => RpcStatusCode::DataLoss,
        Code::Unauthenticated => RpcStatusCode::Unauthenticated,
        Code::Ok | Code::Unknown => RpcStatusCode::Unknown,
    }
}
/// TronGrid mainnet gRPC endpoint.
pub const TRONGRID_MAINNET: &str = "https://grpc.trongrid.io:443";
/// TronGrid mainnet SolidityNode endpoint.
pub const TRONGRID_MAINNET_SOLIDITY: &str = "http://grpc.trongrid.io:50052";
/// TronGrid Nile FullNode endpoint.
pub const TRONGRID_NILE: &str = "http://grpc.nile.trongrid.io:50051";
/// TronGrid Nile SolidityNode endpoint.
pub const TRONGRID_NILE_SOLIDITY: &str = "http://grpc.nile.trongrid.io:50061";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn node_amounts_reject_negative_values_but_accept_zero() {
        assert!(amount(-1).unwrap_err().is_malformed());
        assert_eq!(amount(0).unwrap(), Trx::ZERO);
        assert_eq!(amount(i64::MAX).unwrap().as_sun(), i64::MAX);
    }

    #[test]
    fn negative_node_counters_cannot_wrap_to_large_positive_values() {
        assert!(matches!(unsigned_response(-1, "count"), Err(TransportErrorKind::Malformed(_))));
        assert_eq!(unsigned_response(0, "count").unwrap(), 0);
    }

    #[test]
    fn memo_fee_reads_the_last_change_and_rejects_damaged_histories() {
        assert_eq!(memo_fee("0").unwrap(), 0);
        assert_eq!(memo_fee("42").unwrap(), 42);
        assert_eq!(memo_fee("0:0,100:1,100:2").unwrap(), 2);
        for bad in [
            "",
            "-1",
            "0:1,-1:2",
            "10:1,5:2",
            "0:-1",
            "0:1,2:x",
            "0:1,",
            "x:1,2:3",
            "0:9223372036854775808",
        ] {
            assert!(memo_fee(bad).unwrap_err().is_malformed(), "{bad}");
        }
    }

    #[test]
    fn block_receipts_preserve_order_and_reject_partial_or_unrelated_data() {
        use crate::{
            proto::TransactionInfo,
            types::ReceiptConfirmation::{Included, Solidified},
        };
        let receipt = |id, block_number| TransactionInfo {
            id: vec![id; 32],
            block_number,
            ..Default::default()
        };
        for status in [Included, Solidified] {
            assert!(block_receipts(vec![], 1, status).unwrap().is_empty());
            let valid = block_receipts(vec![receipt(2, 1), receipt(1, 1)], 1, status).unwrap();
            assert_eq!(valid[0].tx_id.as_slice(), &[2; 32]);
            assert_eq!(valid[1].confirmation(), status);
            for bad in [TransactionInfo::default(), receipt(1, 1), receipt(2, 2), receipt(2, 0)] {
                assert!(
                    block_receipts(vec![receipt(1, 1), bad], 1, status).unwrap_err().is_malformed()
                );
            }
        }
    }

    #[tokio::test]
    async fn both_builders_validate_credentials_before_connecting() {
        let invalid_uri = "invalid uri";
        let full = GrpcTransport::builder()
            .with_api_key("secret\n")
            .maybe_api_key(None::<String>)
            .connect(invalid_uri)
            .await
            .err()
            .unwrap();
        let solid = SolidityGrpcTransport::builder()
            .with_api_key("secret\n")
            .maybe_api_key(None::<String>)
            .connect(invalid_uri)
            .await
            .err()
            .unwrap();
        for err in [full, solid] {
            assert!(err.to_string().contains("invalid TronGrid API key"));
            assert!(!format!("{err:?}").contains("secret"));
        }
    }

    const RATE_LIMITED: &str = "protocol error: received message with invalid compression flag: \
        114 (valid flags are 0 and 1) while receiving response with status: 429 Too Many Requests";

    #[test]
    fn a_rate_limit_behind_a_decode_failure_is_reported_as_one() {
        let error = map_status(tonic::Status::internal(RATE_LIMITED));

        assert_eq!(error.status_code(), Some(RpcStatusCode::ResourceExhausted));
        assert_eq!(
            error.to_string(),
            "rpc status resource exhausted: endpoint answered HTTP 429 instead of a gRPC response"
        );
        assert!(error.is_retryable());
    }

    #[test]
    fn a_rejected_api_key_is_told_apart_from_a_missing_one() {
        for (http, expected) in
            [(401, RpcStatusCode::Unauthenticated), (403, RpcStatusCode::PermissionDenied)]
        {
            let message = format!("{HTTP_STATUS_MARKER}{http} Nope");

            let error = map_status(tonic::Status::internal(message));

            assert_eq!(error.status_code(), Some(expected));
            assert!(!error.is_retryable(), "a credential problem does not fix itself");
        }
    }

    #[test]
    fn a_gateway_failure_is_worth_retrying() {
        for http in [502, 503, 504] {
            let message = format!("{HTTP_STATUS_MARKER}{http} Bad Gateway");

            assert!(map_status(tonic::Status::internal(message)).is_retryable());
        }
    }

    #[test]
    fn an_untranslated_status_keeps_tonics_own_report() {
        let message = format!("{HTTP_STATUS_MARKER}418 I am a teapot");

        let error = map_status(tonic::Status::internal(message.clone()));

        assert_eq!(error.status_code(), Some(RpcStatusCode::Internal));
        assert_eq!(error.to_string(), format!("rpc status internal: {message}"));
    }

    #[test]
    fn an_ordinary_node_status_is_untouched() {
        let error = map_status(tonic::Status::not_found("no such block"));

        assert_eq!(error.status_code(), Some(RpcStatusCode::NotFound));
        assert_eq!(error.to_string(), "rpc status not found: no such block");
    }

    #[test]
    fn text_without_an_http_status_is_not_mistaken_for_one() {
        assert_eq!(http_status("plain old failure"), None);
        assert_eq!(http_status(&format!("{HTTP_STATUS_MARKER}not-a-number")), None);
        assert_eq!(http_status(RATE_LIMITED), Some(429));
    }
}

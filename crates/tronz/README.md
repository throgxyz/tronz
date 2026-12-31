# tronz

`tronz` is an async Rust client for TRON gRPC. It exposes the providers from `tron-provider` and re-exports shared types, local signing APIs, and contract bindings from `tron-core`. Use `tronvia` for node HTTP APIs and TronGrid indexer queries.

## Installation

For the `0.7` release series on crates.io:

```sh
cargo add tronz@0.7
```

Or in your `Cargo.toml`:

```toml
tronz = "0.7"
```

Before the release is available, use `cargo add --path ../tronz/crates/tronz`
from an application next to the `tronz` repository.

The default features include the TLS-enabled gRPC provider, contract bindings,
and local signing. The `full` feature adds mnemonic, keystore, and TIP-712 signing support.
Enable `signer-aws` for AWS KMS signing. See the full feature list in the
[`tronz` crate's `Cargo.toml`](https://github.com/throgxyz/tronz/blob/main/crates/tronz/Cargo.toml).

## Examples

### Querying the latest block

```rust,no_run
use tronz::{ProviderBuilder, TronProvider, TRONGRID_MAINNET};

# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let provider = ProviderBuilder::new().connect_grpc(TRONGRID_MAINNET).await?;

let block = provider.get_now_block().await?;
println!("Latest block: {} ({}ms)", block.number, block.timestamp);
# Ok(())
# }
```

When using both SDKs, import each endpoint from its own crate. For example,
`tronz::TRONGRID_NILE` connects to gRPC over plaintext HTTP, while
`tronvia::TRONGRID_NILE` selects the HTTPS API. Only send API keys over TLS.

Use `get_delegated_resource_v1` or `get_delegated_resource_v2` and the matching
`get_delegated_resource_index_v1` or `get_delegated_resource_index_v2` for portable
queries. The unsuffixed methods select Stake 2.0 in tronz and Stake 1.0 in tronvia.

Use `tronz::rpc::types` for transaction models. For optional reads, use
`find_pending_transaction` or `find_contract_info`. Both return `Ok(None)` for
an empty response. If the node reports a duplicate broadcast, look up the
transaction using `error.tx_id()` before considering another send. A duplicate
alone does not establish whether the transaction was confirmed.

Save `pending.tx_id()` before waiting for a receipt. A timeout can include the
last transient polling error. Add `require_success()` to reject failed execution.

Use `with_strict_signer` to require the owner's signer, matching tronvia's
single-signer checks. The existing `with_signer` permits permission-based signing.
The default gRPC Energy filler adds 20% up to 1,000 TRX and uses 20 TRX for
deployment. Set an explicit fee limit for consistent behavior across SDKs.
The gRPC retry budget counts the first attempt. HTTP read retries count
additional GET attempts.

### Sending TRX

Set `TRON_PRIVATE_KEY` to a funded Nile testnet key and `TRON_RECIPIENT` to the
recipient's TRON address.

```rust,no_run
use tronz::{LocalSigner, ProviderBuilder, TronProvider, TRONGRID_NILE, parse_trx};

# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let signer = LocalSigner::from_hex(&std::env::var("TRON_PRIVATE_KEY")?)?;
let recipient = std::env::var("TRON_RECIPIENT")?.parse()?;

let provider = ProviderBuilder::new()
    .with_signer(signer)
    .connect_grpc(TRONGRID_NILE)
    .await?;

let pending = provider
    .send_trx()
    .to(recipient)
    .amount(parse_trx("1")?)
    .send()
    .await?;

println!("Tracking {}", pending.tx_id());
let receipt = pending.get_receipt().await?;
println!("Status: {:?}", receipt.status());
# Ok(())
# }
```

### Querying solidified (irreversible) state

`SolidityProvider` targets a TRON SolidityNode (`WalletSolidity`), which only
serves state confirmed by 2/3+ of the super representatives. It is read-only by
construction — no signer, no broadcast — and `wait_for_success` blocks until a
transaction has solidified *and* its execution succeeded.

```rust,no_run
use tronz::{SolidityProvider, TRONGRID_MAINNET_SOLIDITY};

# async fn example() -> Result<(), Box<dyn std::error::Error>> {
let solidity = SolidityProvider::connect(TRONGRID_MAINNET_SOLIDITY).await?;

let head = solidity.get_now_block().await?;
println!("solidified head: {}", head.number);

let tx_id = std::env::var("TRON_TX_ID")?.parse()?;
let receipt = solidity.wait_for_success(tx_id).await?;
println!("solidified in block {}", receipt.block_number);
# Ok(())
# }
```

### Type-safe contract bindings

Enable `contract` to use `tron_sol!` for typed call and event builders. The
generated code resolves everything through this crate, so no Alloy dependency
has to be added alongside it.

```rust,no_run
# #[cfg(feature = "contract")]
# mod contract_example {
use tronz::{ProviderBuilder, TRONGRID_MAINNET, primitives::Address};

tronz::tron_sol! {
    #[sol(rpc)]
    interface IERC20 {
        function balanceOf(address owner) external view returns (uint256);
    }
}

async fn example() -> Result<(), Box<dyn std::error::Error>> {
    let provider = ProviderBuilder::new().connect_grpc(TRONGRID_MAINNET).await?;
    let usdt: Address = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".parse()?;

    let token = IERC20::new(usdt, provider);
    let balance = token.balanceOf(usdt).call().await?;
    println!("balance: {balance}");
    Ok(())
}
# }
# fn main() {}
```

For standalone examples using the published SDK, see [throgxyz/examples](https://github.com/throgxyz/examples).

## Upgrading from an earlier release

Applications using imports such as `tronz::ProviderBuilder`, `tronz::Address`,
and `tronz::LocalSigner` can keep those imports. Cargo resolves the shared
`tron-core` packages through the `tronz` dependency.

- Use `tronz::providers` for provider APIs and enable `signer-aws` to use
  `tronz::AwsSigner` if you previously imported the provider or AWS signer
  packages directly.
- Use `tronvia` in place of `provider-http`, `connect_http`, and `tronz::indexer`.
- Use `AccountInfo::balance()` to read a balance. Transaction queries return
  `Transaction` with the execution results supplied by the node. Construct a
  `SignedTransaction` with `SignedTransaction::new` when preparing a broadcast.

## Crates

| Crate | Description |
|-------|-------------|
| [`tronz`] | Public SDK crate and application entry point |
| `tron-abi` | Native TRON ABI metadata and optional Alloy JSON ABI conversion |
| `tron-primitives` | `Address`, `Trx`, `ResourceCode`, signatures |
| `tron-rpc-types` | TRON domain types and protobuf messages |
| `tron-signer` | `TronSigner`, `TronSignerSync`, `TronNetworkWallet`, `TronWallet`, and `LocalSigner` |
| [`tron-provider`] | FullNode and SolidityNode transports/providers, fillers, and builders |
| `tron-contract` | TRC20 / TRC721 bindings, deployment, calls, and event filters |
| `tron-sol-macro` | `tron_sol!` procedural macro for provider-bound contract bindings |
| [`tron-signer-aws`] | AWS KMS signer (`signer-aws` feature) |

[`tronz`]: https://github.com/throgxyz/tronz/tree/main/crates/tronz
[`tron-provider`]: https://github.com/throgxyz/tronz/tree/main/crates/provider
[`tron-signer-aws`]: https://github.com/throgxyz/tronz/tree/main/crates/signer-aws

## Supported Rust Versions (MSRV)

The minimum supported Rust version is **1.91.1**.

## Contributing

See [CONTRIBUTING.md](../../CONTRIBUTING.md).

## License

Licensed under either of [Apache License, Version 2.0](../../LICENSE-APACHE) or
[MIT license](../../LICENSE-MIT) at your option.

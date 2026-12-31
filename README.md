# Tronz

An async Rust client for the [TRON](https://tron.network) gRPC APIs, inspired by [Alloy](https://github.com/alloy-rs/alloy).

`tron-provider` connects to FullNodes and SolidityNodes over gRPC. The `tronz` crate re-exports shared types, signing APIs, and contract bindings from `tron-core` and offers an optional AWS KMS signer. Use `tronvia` for node HTTP APIs and TronGrid indexer queries.

[![Crates.io](https://img.shields.io/crates/v/tronz.svg)](https://crates.io/crates/tronz)
[![docs.rs](https://docs.rs/tronz/badge.svg)](https://docs.rs/tronz)
[![License: MIT / Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue.svg)](#license)
[![Rust 1.91.1+](https://img.shields.io/badge/rust-1.91.1%2B-orange.svg)](https://www.rust-lang.org)
[![CI](https://github.com/throgxyz/tronz/actions/workflows/ci.yml/badge.svg)](https://github.com/throgxyz/tronz/actions/workflows/ci.yml)

## Features

- **gRPC transport** — connects to TronGrid, FullNodes, and SolidityNodes via tonic
- **Solidified state** — read-only `SolidityProvider` queries irreversible blocks, accounts, transactions, and contract state
- **Resilient by default** — per-call timeouts plus automatic retries with exponential back-off and jitter, configurable via `ProviderBuilder` / `GrpcTransport::builder()`
- **Failover** — load-balance and fail over across multiple equivalent endpoints (`with_endpoints`, tonic `balance_list`)
- **Typed provider** — fluent builder API for every native contract operation
- **Filler chain** — automatic fee-limit and signing, plus optional explicit TAPOS overrides (mirrors alloy's `JoinFill`)
- **TRX / TRC10 / TRC20** — transfers, balance queries, and token metadata
- **Staking** — Stake 2.0 (freeze, unfreeze, delegate, undelegate, claim rewards) and Stake 1.0 legacy (`freeze_balance_v1`, `unfreeze_balance_v1`)
- **HD wallets** — BIP-39 mnemonic generation and BIP-44 key derivation (`signer-mnemonic` feature, TRON coin type 195)
- **Keystore** — Web3 Secret Storage V3 encrypt/decrypt (`signer-keystore` feature, compatible with TronLink and gotron-sdk)
- **AWS KMS** — sign with a key that never leaves the HSM (`signer-aws` feature, `AwsSigner`)
- **`tron_sol!` macro** — type-safe contract bindings with typed call/event builders and JSON ABI file path support (superset of alloy's `sol!`)
- **TRC721** — `Trc721Instance`: `transfer_from`, `approve`, `owner_of`, `token_uri`, and standard ERC-721 queries
- **Contract deploy & call** — native `TronAbi` metadata with an Alloy `JsonAbi` bridge, `DeployBuilder`, dynamic calls, and energy estimation
- **Event decoding** — decode and filter logs with `SolEvent`
- **Votes & account management** — SR voting, account activation, name and permission updates
- **Super representatives** — `WitnessApi`: become SR, update URL, update brokerage ratio
- **Governance** — `GovernanceApi`: list, query, submit, approve, and cancel chain-parameter proposals
- **TRC10 extended** — participate in ICOs, release frozen supply, update token metadata, look up by name

## Sponsors

tronz is grateful to the organizations that support its ongoing development
and maintenance.

<p align="center">
  <a href="https://catfee.io">
    <img src="./assets/sponsors/catfee.png" alt="CatFee logo" width="112">
  </a>
  <br>
  <strong><a href="https://catfee.io">CatFee.IO|TRON Service Provider</a></strong>
  <br>
  <sub>Project Sponsor</sub>
</p>

## Installation

For the `0.7` release series on crates.io:

```sh
cargo add tronz@0.7
```

Or add it to your `Cargo.toml` manually:

```toml
[dependencies]
tronz = "0.7"
```

For local development, run the following command from an application next to the
`tronz` repository. Cargo downloads the shared Core 0.7 crates from crates.io.

```sh
cargo add --path ../tronz/crates/tronz
```

The standalone quick-start programs also use Tokio and `anyhow`.

```sh
cargo add tokio --features macros,rt-multi-thread
cargo add anyhow
```

Optional features:

| Feature | Adds |
|---|---|
| `full` | Adds mnemonic support, keystores, and TIP-712 signing |
| `signer-mnemonic` | BIP-39 mnemonic generation + BIP-44 HD derivation (`MnemonicBuilder`) |
| `signer-keystore` | Web3 Secret Storage V3 encrypt/decrypt (`LocalSigner::encrypt_keystore`, `decrypt_keystore`) |
| `signer-tip712` | TIP-712 typed-data signing (`TronSigner::sign_typed_data`) — TronWeb `signTypedData`-compatible |
| `signer-aws` | AWS KMS signer (`AwsSigner`) — the private key never leaves the HSM |
| `provider-grpc` | gRPC transport without TLS — use for local or private nodes |

## Quick start

### Read the latest block

```rust,no_run
use tronz::{ProviderBuilder, TronProvider, TRONGRID_MAINNET};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let provider = ProviderBuilder::new()
        .connect_grpc(TRONGRID_MAINNET)
        .await?;

    let block = provider.get_now_block().await?;
    println!("block #{} at {}ms", block.number, block.timestamp);
    Ok(())
}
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

### Send TRX

Set `TRON_PRIVATE_KEY` to a funded Nile testnet key and `TRON_RECIPIENT` to the
recipient's TRON address.

```rust,no_run
use tronz::{LocalSigner, ProviderBuilder, TronProvider, Trx, TRONGRID_NILE};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let signer = LocalSigner::from_hex(&std::env::var("TRON_PRIVATE_KEY")?)?;
    let to = std::env::var("TRON_RECIPIENT")?.parse()?;

    let provider = ProviderBuilder::new()
        .with_signer(signer)
        .connect_grpc(TRONGRID_NILE)
        .await?;

    let pending = provider
        .send_trx()
        .to(to)
        .amount(Trx::from_sun(1_000_000)?) // 1 TRX
        .send()
        .await?;

    println!("Tracking {}", pending.tx_id());
    let receipt = pending.require_success().get_receipt().await?;
    println!("included in block #{}", receipt.block_number);
    Ok(())
}
```

### Send from a multisig account

`.build()` stops at the unsigned transaction so several keys can sign it, and
`.permission_id(id)` authorizes through an active permission instead of the
account's owner permission.

```rust,no_run
use tronz::{
    LocalSigner, ProviderBuilder, TronNetworkWallet, TronProvider, TronWallet, Trx,
    TRONGRID_NILE,
};
use tronz::providers::types::SignedTransaction;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let a = LocalSigner::from_hex("FIRST_PRIVATE_KEY")?;
    let b = LocalSigner::from_hex("SECOND_PRIVATE_KEY")?;
    let account = "TMultisigAccount".parse()?;
    let to = "TRecipientAddress".parse()?;

    let mut wallet = TronWallet::new(a.clone());
    wallet.register_signer(b.clone());

    let provider = ProviderBuilder::new()
        .wallet(wallet.clone())
        .connect_grpc(TRONGRID_NILE)
        .await?;

    let raw = provider
        .send_trx()
        .from(account)
        .to(to)
        .amount(Trx::from_sun(1_000_000)?)
        .permission_id(2)
        .build()
        .await?;

    let keys = [a.address(), b.address()];
    let signatures = wallet.sign_hash_with_many(&keys, &raw.tx_id()).await?;
    let signed = SignedTransaction::new(raw, signatures)?;

    // Check the threshold before spending bandwidth on a rejected transaction.
    let weight = provider.get_transaction_sign_weight(&signed).await?;
    if weight.current_weight >= weight.required_weight {
        provider.broadcast(signed).await?;
    }
    Ok(())
}
```

### Call a TRC20 contract

```rust,no_run
use tronz::{ProviderBuilder, TronProvider, TRONGRID_MAINNET};
use tronz::contract::Trc20Ext as _;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let provider = ProviderBuilder::new()
        .connect_grpc(TRONGRID_MAINNET)
        .await?;

    // USDT on mainnet
    let usdt = "TR7NHqjeKQxGTCi8q8ZY4pL8otSzgjLj6t".parse()?;
    let holder = "THoldersAddress".parse()?;

    let token = provider.trc20(usdt).caller(holder);
    let balance = token.balance_of(holder).await?;
    let decimals = token.decimals().await?;

    println!("balance: {} (decimals: {})", balance, decimals);
    Ok(())
}
```

When polling through `PendingContractTx`, `get_receipt()` returns the receipt even
if execution failed. Use `get_successful_receipt()` when later operations depend
on successful execution. On a confirmation timeout, `ContractError::tx_id()`
returns the transaction ID so you can resume polling before deciding whether to retry.

### Stake TRX and delegate energy

```rust,no_run
use tronz::{LocalSigner, ProviderBuilder, TronProvider, ResourceCode, TRONGRID_NILE, parse_trx};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let signer = LocalSigner::from_hex("YOUR_PRIVATE_KEY")?;
    let receiver = "TReceiverAddress".parse()?;

    let provider = ProviderBuilder::new()
        .with_signer(signer)
        .connect_grpc(TRONGRID_NILE)
        .await?;

    // Freeze 100 TRX for energy
    provider
        .freeze_balance()
        .amount(parse_trx("100")?)
        .resource(ResourceCode::Energy)
        .send()
        .await?
        .require_success()
        .get_receipt()
        .await?;

    // Delegate the energy to another account
    provider
        .delegate_resource()
        .resource(ResourceCode::Energy)
        .amount(parse_trx("100")?)
        .to(receiver)
        .send()
        .await?
        .require_success()
        .get_receipt()
        .await?;

    Ok(())
}
```

### Derive a signer from a mnemonic phrase

```rust,no_run
use tronz::{MnemonicBuilder, TronSigner, coins_bip39::English};

fn main() -> anyhow::Result<()> {
    let phrase = "abandon abandon abandon abandon abandon abandon \
                  abandon abandon abandon abandon abandon about";

    // Default path: m/44'/195'/0'/0/0 (TRON BIP-44 coin type 195)
    let signer = MnemonicBuilder::<English>::default()
        .phrase(phrase)
        .index(0)?
        .build()?;
    println!("address: {}", signer.address());

    // Generate a fresh random 24-word mnemonic
    let (signer, phrase) = MnemonicBuilder::<English>::default()
        .word_count(24)
        .build_random()?;
    println!("new phrase: {phrase}");
    println!("address:    {}", signer.address());
    Ok(())
}
```

Requires the `signer-mnemonic` feature.

### Encrypt and decrypt a keystore

```rust,no_run
use tronz::{LocalSigner, TronSigner};

fn main() -> anyhow::Result<()> {
    let signer = LocalSigner::from_hex("YOUR_PRIVATE_KEY")?;

    // Encrypt to a JSON file (scrypt N=2^18, AES-128-CTR)
    let dir = std::path::Path::new("/tmp");
    let path = signer.encrypt_keystore(dir, "my-password")?;
    println!("saved: {}", path.display());

    // Decrypt back
    let recovered = LocalSigner::decrypt_keystore(&path, "my-password")?;
    assert_eq!(signer.address(), recovered.address());
    Ok(())
}
```

Requires the `signer-keystore` feature. The format is compatible with TronLink and gotron-sdk.

### Query governance proposals

```rust,no_run
use tronz::{ProviderBuilder, TRONGRID_MAINNET};
use tronz::providers::ext::GovernanceApi as _;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let provider = ProviderBuilder::new()
        .connect_grpc(TRONGRID_MAINNET)
        .await?;

    let proposals = provider.list_proposals().await?;
    for p in &proposals {
        println!("proposal #{}: {:?}", p.proposal_id, p.state);
    }

    let p = provider.get_proposal_by_id(1).await?;
    println!("proposal #1 parameters: {:?}", p.parameters);
    Ok(())
}
```

### List super representatives

```rust,no_run
use tronz::{ProviderBuilder, TronProvider, TRONGRID_MAINNET};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let provider = ProviderBuilder::new()
        .connect_grpc(TRONGRID_MAINNET)
        .await?;

    let mut witnesses = provider.list_witnesses().await?;
    witnesses.sort_by_key(|w| std::cmp::Reverse(w.vote_count));
    for w in witnesses.iter().take(5) {
        println!("{}: {} votes", w.address, w.vote_count);
    }
    Ok(())
}
```

### Query solidified (irreversible) state

`SolidityProvider` talks to a TRON **SolidityNode** (`WalletSolidity`), which only
serves state confirmed by 2/3+ of the super representatives — i.e. irreversible.
It is read-only by construction: no signer, no fillers, no broadcast. Use it when
finality matters (exchange credits, settlement) and poll `wait_for_success` to
block until a transaction has solidified and its execution succeeded.

```rust,no_run
use tronz::{SolidityProvider, TRONGRID_MAINNET_SOLIDITY};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let solidity = SolidityProvider::connect(TRONGRID_MAINNET_SOLIDITY).await?;

    // Latest solidified head.
    let head = solidity.get_now_block().await?;
    println!("solidified head: {}", head.number);

    // Block until a broadcast transaction is solidified *and* succeeded.
    let tx_id = std::env::var("TRON_TX_ID")?.parse()?;
    let receipt = solidity.wait_for_success(tx_id).await?;
    println!("solidified in block {}", receipt.block_number);
    Ok(())
}
```

After broadcasting on a FullNode, pass the pending handle to the
`SolidityProvider` to wait for a successful, solidified receipt.

```rust,no_run
use tronz::{Address, SolidityProvider, TronProvider, Trx};

# async fn send_and_confirm(
#     provider: &impl TronProvider,
#     solidity: &SolidityProvider,
#     to: Address,
#     amount: Trx,
# ) -> anyhow::Result<()> {
let pending = provider.send_trx().to(to).amount(amount).send().await?;
let receipt = pending.require_success().get_solidified_receipt(solidity).await?;
println!("solidified in block #{}", receipt.block_number);
# Ok(())
# }
```

## Crates

Source builds resolve the shared `tron-core` packages from crates.io. See [CONTRIBUTING.md](CONTRIBUTING.md) for build and protobuf generation commands.

| Crate | Description |
|---|---|
| [`tronz`](https://crates.io/crates/tronz) | Public SDK crate and application entry point |
| `tron-primitives` | `Address`, `Trx`, `ResourceCode`, `RecoverableSignature` |
| `tron-abi` | Native TRON ABI metadata and optional Alloy `JsonAbi` conversion |
| `tron-rpc-types` | TRON domain types and protobuf messages |
| `tron-signer` | `TronSigner`, `TronSignerSync`, `TronNetworkWallet`, `TronWallet`, and `LocalSigner` |
| [`tron-provider`](crates/provider) | Internal gRPC providers, transports, fillers, and extension traits |
| `tron-contract` | `ContractInstance`, `DeployBuilder`, TRC20 bindings, event decoding |
| `tron-sol-macro` | `tron_sol!` procedural macro |
| [`tron-signer-aws`](crates/signer-aws) | Internal AWS KMS signer exposed through `tronz` with the `signer-aws` feature |

## Extension traits

Import these to unlock additional methods on any provider:

| Trait | Import | Methods |
|---|---|---|
| `Trc10Api` | `use tronz::providers::ext::Trc10Api as _` | issue, transfer, balance, participate, update, look up by name |
| `WitnessApi` | `use tronz::providers::ext::WitnessApi as _` | list SRs, brokerage, become SR, update URL/brokerage |
| `GovernanceApi` | `use tronz::providers::ext::GovernanceApi as _` | list/fetch proposals, submit, approve, cancel |
| `ExchangeApi` | `use tronz::providers::ext::ExchangeApi as _` | create exchange, inject/withdraw liquidity, trade |
| `MarketApi` | `use tronz::providers::ext::MarketApi as _` | market orders, sell/cancel, query prices |

## Examples

The standalone examples repository uses a published `tronz` release. Its
network examples default to Nile unless an example specifies another endpoint.
For examples that compile against this checkout, use the Quick start above.
See [throgxyz/examples](https://github.com/throgxyz/examples).

```bash
git clone https://github.com/throgxyz/examples
cd examples

# Read-only queries (no key needed)
cargo run -p examples-queries --example query
cargo run -p examples-queries --example list_witnesses
cargo run -p examples-queries --example governance_list

# Set TRON_PRIVATE_KEY to a funded Nile testnet key before running write examples.
cargo run -p examples-transfers --example transfer_trx

# TRC20 balance + transfer
cargo run -p examples-trc20 --example trc20

# Stake 2.0: freeze + delegate + claim rewards
cargo run -p examples-staking --example stake

# TRC10: issue a new token
cargo run -p examples-trc10 --example trc10_issue

# Deploy and call a smart contract
cargo run -p examples-contracts --example contract_deploy

# HD wallet: derive from mnemonic
cargo run -p examples-signers --example signer_mnemonic
```

## Endpoints

| Network | Constant | Endpoint |
|---|---|---|
| Mainnet (TLS) | `TRONGRID_MAINNET` | `https://grpc.trongrid.io:443` |
| Mainnet SolidityNode | `TRONGRID_MAINNET_SOLIDITY` | `http://grpc.trongrid.io:50052` |
| Nile testnet | `TRONGRID_NILE` | `http://grpc.nile.trongrid.io:50051` |
| Nile SolidityNode | `TRONGRID_NILE_SOLIDITY` | `http://grpc.nile.trongrid.io:50061` |

```rust,no_run
use tronz::{
    TRONGRID_MAINNET, TRONGRID_MAINNET_SOLIDITY, TRONGRID_NILE,
    TRONGRID_NILE_SOLIDITY,
};
```

## Minimum Supported Rust Version

**1.91.1** (Rust 2024 edition).

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.

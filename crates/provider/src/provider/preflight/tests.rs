use std::collections::HashMap;

use prost::Message as _;
use tronz_primitives::{Address, ResourceCode, Trx};
use tronz_rpc_types::{proto, proto::transaction::contract::ContractType, test_utils::block};

use crate::{
    RootProvider, TronProvider,
    transport::mock::MockTransport,
    types::{
        AccountInfo, AccountResource, ConstantCallResult, DelegatedResource, FreezeV2,
        RawTransaction, SmartContractInfo, UnfreezeV2,
    },
};

fn owner() -> Address {
    Address::from_evm_bytes([1; 20])
}

fn receiver() -> Address {
    Address::from_evm_bytes([2; 20])
}

fn transaction(kind: ContractType, parameter: impl prost::Message) -> RawTransaction {
    let raw = proto::transaction::Raw {
        ref_block_bytes: vec![1; 2],
        ref_block_hash: vec![2; 8],
        timestamp: 1_700_000_000_000,
        expiration: 1_700_000_060_000,
        contract: vec![proto::transaction::Contract {
            r#type: kind as i32,
            parameter: Some(prost_types::Any {
                type_url: format!("type.googleapis.com/protocol.{}", kind.as_str_name()),
                value: parameter.encode_to_vec(),
            }),
            ..Default::default()
        }],
        ..Default::default()
    };
    RawTransaction::decode(
        proto::Transaction { raw_data: Some(raw), ..Default::default() }.encode_to_vec(),
    )
    .unwrap()
}

fn freeze(amount: i64) -> RawTransaction {
    transaction(
        ContractType::FreezeBalanceV2Contract,
        proto::FreezeBalanceV2Contract {
            owner_address: owner().as_bytes().to_vec(),
            frozen_balance: amount,
            resource: 1,
        },
    )
}

fn unfreeze(amount: i64) -> RawTransaction {
    transaction(
        ContractType::UnfreezeBalanceV2Contract,
        proto::UnfreezeBalanceV2Contract {
            owner_address: owner().as_bytes().to_vec(),
            unfreeze_balance: amount,
            resource: 1,
        },
    )
}

fn delegate(period: Option<i64>) -> RawTransaction {
    transaction(
        ContractType::DelegateResourceContract,
        proto::DelegateResourceContract {
            owner_address: owner().as_bytes().to_vec(),
            receiver_address: receiver().as_bytes().to_vec(),
            balance: 1_000_000,
            resource: 1,
            lock: period.is_some(),
            lock_period: period.unwrap_or_default(),
        },
    )
}

fn reclaim() -> RawTransaction {
    transaction(
        ContractType::UnDelegateResourceContract,
        proto::UnDelegateResourceContract {
            owner_address: owner().as_bytes().to_vec(),
            receiver_address: receiver().as_bytes().to_vec(),
            balance: 1_000_000,
            resource: 1,
        },
    )
}

fn withdraw() -> RawTransaction {
    transaction(
        ContractType::WithdrawExpireUnfreezeContract,
        proto::WithdrawExpireUnfreezeContract { owner_address: owner().as_bytes().to_vec() },
    )
}

const ONE: Trx = Trx::from_sun_unchecked(1_000_000);

fn mock_node() -> MockTransport {
    let mock = MockTransport::new();
    let mut sender = AccountInfo::new(owner(), Trx::ZERO);
    sender.frozen_v2.push(FreezeV2::new(ResourceCode::Energy, ONE));
    sender.unfrozen_v2.push(UnfreezeV2::new(ResourceCode::Energy, ONE, 5000));
    let mut resources = AccountResource::default();
    resources.free_bandwidth_limit = 1000;
    let parameters: HashMap<String, i64> = [
        ("getUnfreezeDelayDays", 14),
        ("getAllowDelegateResource", 1),
        ("getMaxDelegateLockPeriod", 100_000),
        ("getMultiSignFee", 1_000_000),
        ("getTransactionFee", 1000),
        ("getCreateNewAccountBandwidthRate", 2),
        ("getCreateNewAccountFeeInSystemContract", 1_000_000),
        ("getCreateAccountFee", 100_000),
        ("getEnergyFee", 0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    mock.push_ok("get_account", sender)
        .push_ok("get_account_resource", resources)
        .push_ok("get_chain_parameters", parameters);
    mock
}

#[tokio::test]
async fn rejects_zero_signatures_and_mistyped_any_before_rpc() {
    let node = RootProvider::new(MockTransport::new());
    let tx = freeze(1_000_000);
    let err = node.preflight(&tx, 0).await.unwrap_err();
    assert!(err.to_string().contains("at least one signature"));
    let mut raw = proto::transaction::Raw::decode(tx.raw_data_bytes().unwrap()).unwrap();
    raw.contract[0].parameter.as_mut().unwrap().type_url =
        "type.googleapis.com/protocol.TransferContract".into();
    let wrong = RawTransaction::decode(
        proto::Transaction { raw_data: Some(raw), ..Default::default() }.encode_to_vec(),
    )
    .unwrap();
    assert!(node.preflight(&wrong, 1).await.unwrap_err().to_string().contains("type URL"));
}

#[tokio::test]
async fn freeze_reserves_principal_and_charges_multisign_once_with_two_bandwidth_scenarios() {
    let tx = freeze(2_000_000);
    let quote = RootProvider::new(mock_node()).preflight(&tx, 3).await.unwrap();
    assert_eq!(quote.bandwidth_required, tx.estimate_bandwidth(3).unwrap());
    assert!(quote.relies_on_free_bandwidth);
    assert_eq!(quote.multi_sign_fee, ONE);
    assert_eq!(quote.total_burn, ONE);
    assert_eq!(quote.trx_balance_shortfall.as_sun(), 3_000_000);
    let byte_fee = i64::try_from(quote.bandwidth_required).unwrap() * 1000;
    assert_eq!(quote.total_burn_without_free_bandwidth.as_sun(), 1_000_000 + byte_fee);
    assert_eq!(quote.trx_balance_shortfall_without_free_bandwidth.as_sun(), 3_000_000 + byte_fee);
    assert!(RootProvider::new(mock_node()).preflight(&freeze(999_999), 1).await.is_err());
}

#[tokio::test]
async fn unfreeze_checks_stake_and_slots_and_withdraw_checks_maturity_without_crediting_balance() {
    for (amount, slots, ok) in [(1_000_000, 1_i64, true), (1, 0, false), (1_000_001, 1, false)] {
        let mock = mock_node();
        mock.push_ok("get_available_unfreeze_count", slots);
        assert_eq!(RootProvider::new(mock).preflight(&unfreeze(amount), 1).await.is_ok(), ok);
    }
    for (time, available, ok) in
        [(4999, Trx::ZERO, false), (5000, Trx::ZERO, false), (5000, ONE, true)]
    {
        let mock = mock_node();
        mock.push_ok("get_now_block", block(1, time))
            .push_ok("get_can_withdraw_unfreeze_amount", available);
        let result = RootProvider::new(mock).preflight(&withdraw(), 2).await;
        assert_eq!(result.is_ok(), ok);
        if let Ok(quote) = result {
            assert_eq!(quote.trx_balance_shortfall, ONE);
        }
    }
}

#[tokio::test]
async fn delegation_requires_non_contract_receiver_and_cannot_shorten_lock() {
    for (kind, expiry, ok) in
        [(None, 0, false), (Some(2), 0, false), (Some(0), 8001, false), (Some(1), 8000, true)]
    {
        let mock = mock_node();
        mock.push_ok("get_can_delegate_max", ONE)
            .push_ok("get_account_type", kind)
            .push_ok("get_now_block", block(1, 5000))
            .push_ok(
                "get_delegated_resource",
                vec![DelegatedResource::new(owner(), receiver(), Trx::ZERO, ONE, 0, expiry)],
            );
        let result = RootProvider::new(mock).preflight(&delegate(Some(1)), 1).await;
        assert_eq!(result.is_ok(), ok);
    }
}

#[tokio::test]
async fn reclaim_only_uses_unlocked_v2_stake_after_expiry() {
    for (expiry, ok) in [(4999, true), (5000, false)] {
        let mock = mock_node();
        mock.push_ok("get_now_block", block(1, 5000)).push_ok(
            "get_delegated_resource",
            vec![DelegatedResource::new(owner(), receiver(), Trx::ZERO, ONE, 0, expiry)],
        );
        assert_eq!(RootProvider::new(mock).preflight(&reclaim(), 1).await.is_ok(), ok);
    }
}

#[tokio::test]
async fn account_creation_and_native_transfers_cannot_activate_with_free_bandwidth() {
    let from = owner().as_bytes().to_vec();
    let to = receiver().as_bytes().to_vec();
    for (tx, principal) in [
        (
            transaction(
                ContractType::TransferContract,
                proto::TransferContract {
                    owner_address: from.clone(),
                    to_address: to.clone(),
                    amount: 7,
                },
            ),
            7,
        ),
        (
            transaction(
                ContractType::TransferAssetContract,
                proto::TransferAssetContract {
                    owner_address: from.clone(),
                    to_address: to.clone(),
                    asset_name: b"1000001".to_vec(),
                    amount: 7,
                },
            ),
            0,
        ),
        (
            transaction(
                ContractType::AccountCreateContract,
                proto::AccountCreateContract {
                    owner_address: from,
                    account_address: to,
                    r#type: 0,
                },
            ),
            0,
        ),
    ] {
        let mock = mock_node();
        mock.push_ok("get_account", AccountInfo::unactivated(receiver()));
        let quote = RootProvider::new(mock).preflight(&tx, 1).await.unwrap();
        assert!(quote.activates_recipient);
        assert!(!quote.relies_on_free_bandwidth);
        assert_eq!(quote.bandwidth_required, tx.estimate_bandwidth(1).unwrap() * 2);
        assert_eq!(quote.total_burn, quote.total_burn_without_free_bandwidth);
        assert_eq!(quote.trx_balance_shortfall.as_sun(), 1_100_000 + principal);
    }
}

#[tokio::test]
async fn contract_call_uses_energy_price_fallback_and_caps_origin_share() {
    let tx = transaction(
        ContractType::TriggerSmartContract,
        proto::TriggerSmartContract {
            owner_address: owner().as_bytes().to_vec(),
            contract_address: receiver().as_bytes().to_vec(),
            ..Default::default()
        },
    );
    let mock = mock_node();
    let mut contract = SmartContractInfo::default();
    contract.address = Some(receiver());
    contract.origin_address = Some(Address::from_evm_bytes([3; 20]));
    contract.consume_user_resource_percent = 50;
    contract.origin_energy_limit = 20;
    let mut origin = AccountResource::default();
    origin.energy_limit = 30;
    mock.push_ok("get_contract", contract).push_ok("get_account_resource", origin).push_ok(
        "trigger_constant_contract",
        ConstantCallResult { energy_used: 100, output: Default::default(), revert_reason: None },
    );
    let quote = RootProvider::new(mock).preflight(&tx, 1).await.unwrap();
    assert_eq!(quote.deployer_energy_contribution, 20);
    assert_eq!(quote.energy_fee.as_sun(), 8000);
    assert!(quote.fee_limit_exceeded);
}

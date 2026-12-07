//! Read-only resource and fee estimates for a transaction before broadcast.

use std::collections::HashMap;

use tronz_primitives::{Address, Trx};

use crate::{
    Error, Result, TransportErrorKind, TronProvider,
    types::{ContractType, RawTransaction, TriggerSmartContract},
};

/// Estimated resource requirements and TRX costs at the queried node state.
///
/// Contract Energy is split using the contract's sharing parameters and the
/// deployer's current quota. TRC-10 quotes assume no issuer-sponsored Bandwidth.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct ResourcePreflight {
    /// Whether this native transaction would activate the recipient.
    pub activates_recipient: bool,
    /// Bandwidth needed to pay with account resources, including any activation multiplier.
    pub bandwidth_required: u64,
    /// Additional Bandwidth needed in an eligible quota to avoid a TRX charge.
    pub bandwidth_shortfall: u64,
    /// Energy reported by the simulated contract call.
    pub energy_required: u64,
    /// Estimated Energy provided by the contract deployer.
    pub deployer_energy_contribution: u64,
    /// Estimated caller-side Energy after the deployer's contribution.
    pub caller_energy_required: u64,
    /// Caller-side Energy beyond the sender's remaining quota.
    pub energy_shortfall: u64,
    /// Estimated TRX burned for Bandwidth.
    pub bandwidth_fee: Trx,
    /// Estimated TRX burned for Energy.
    pub energy_fee: Trx,
    /// System-contract account creation fee.
    pub activation_fee: Trx,
    /// Fee for a nonempty memo.
    pub memo_fee: Trx,
    /// Total estimated TRX charged as fees.
    pub total_burn: Trx,
    /// Additional TRX needed to cover the amount sent and the estimated fees.
    pub trx_balance_shortfall: Trx,
    /// Whether the simulation's caller-side Energy exceeds the transaction fee limit.
    pub fee_limit_exceeded: bool,
}

enum Operation {
    Native { recipient: Address, amount: i64, creates_account: bool },
    Trigger(TriggerSmartContract),
}

impl Operation {
    fn from_contract(operation: ContractType) -> Option<Self> {
        Some(match operation {
            ContractType::Transfer(transfer) => Self::Native {
                recipient: transfer.to_address,
                amount: transfer.amount.as_sun(),
                creates_account: false,
            },
            ContractType::TransferAsset(transfer) => {
                Self::Native { recipient: transfer.to_address, amount: 0, creates_account: false }
            }
            ContractType::CreateAccount(create) => {
                Self::Native { recipient: create.account_address, amount: 0, creates_account: true }
            }
            ContractType::TriggerSmartContract(call) => Self::Trigger(call),
            _ => return None,
        })
    }
}

pub(super) async fn preflight(
    provider: &(impl TronProvider + ?Sized),
    tx: &RawTransaction,
    signature_count: u64,
) -> Result<ResourcePreflight> {
    if tx.has_execution_results() {
        return Err(Error::local_usage_str("preflight requires an unexecuted transaction"));
    }
    let raw = tx.details().map_err(Error::transport)?;
    let [contract] = raw.contracts.as_slice() else {
        return Err(Error::local_usage_str("preflight requires exactly one contract"));
    };
    let (owner, operation) = contract
        .decode_operation()
        .map_err(Error::transport)?
        .and_then(|contract| {
            let owner = contract.owner_address();
            Operation::from_contract(contract).map(|operation| (owner, operation))
        })
        .ok_or_else(|| {
            Error::Transport(TransportErrorKind::Unsupported(format!(
                "resource preflight for contract type {}",
                contract.kind
            )))
        })?;

    let (sender, resources, parameters) = futures::try_join!(
        provider.get_account(owner),
        provider.get_account_resource(owner),
        provider.chain_parameters(),
    )?;
    if !sender.is_activated() {
        return Err(Error::local_usage_str("transaction sender is not activated"));
    }

    let (activates_recipient, amount, energy_required, deployer_energy_contribution) =
        match operation {
            Operation::Native { recipient, amount, creates_account } => {
                let activated = if recipient == owner {
                    true
                } else {
                    provider.get_account(recipient).await?.is_activated()
                };
                if activated && creates_account {
                    return Err(Error::local_usage_str(
                        "account creation recipient is already activated",
                    ));
                }
                (!activated, nonnegative(amount, "transfer amount")?, 0, 0)
            }
            Operation::Trigger(call) => {
                let amount = nonnegative(call.call_value.as_sun(), "call_value")?;
                let contract = call.contract_address;
                let (energy, policy) = futures::try_join!(
                    async {
                        provider
                            .estimate_energy_via_constant_call(call)
                            .await
                            .map_err(super::contract_map::provider_error_from_contract)
                    },
                    provider.contract_energy_policy(contract),
                )?;
                let energy = nonnegative(energy, "energy_used")?;
                let share = if owner != policy.origin && policy.caller_percent < 100 && energy > 0 {
                    let percent =
                        nonnegative(policy.caller_percent, "consume_user_resource_percent")?;
                    let cap = nonnegative(policy.origin_limit, "origin_energy_limit")?;
                    let contract_share = multiply(energy, 100 - percent)? / 100;
                    if cap == 0 || contract_share == 0 {
                        0
                    } else {
                        let origin = provider.get_account_resource(policy.origin).await?;
                        let available =
                            remaining(origin.energy_limit, origin.energy_used, "deployer energy")?;
                        contract_share.min(cap).min(available)
                    }
                } else {
                    0
                };
                (false, amount, energy, share)
            }
        };

    let mut bandwidth_required =
        tx.estimate_bandwidth(signature_count).map_err(Error::transport)?;
    let staked =
        remaining(resources.bandwidth_limit, resources.bandwidth_used, "staked bandwidth")?;
    let free =
        remaining(resources.free_bandwidth_limit, resources.free_bandwidth_used, "free bandwidth")?;
    let activation_fee = if activates_recipient {
        bandwidth_required = multiply(
            bandwidth_required,
            parameter(&parameters, "getCreateNewAccountBandwidthRate")?,
        )?;
        parameter(&parameters, "getCreateNewAccountFeeInSystemContract")?
    } else {
        0
    };
    let eligible_bandwidth = if activates_recipient { staked } else { staked.max(free) };
    let bandwidth_shortfall = bandwidth_required.saturating_sub(eligible_bandwidth);
    let bandwidth_fee = if bandwidth_shortfall == 0 {
        0
    } else if activates_recipient {
        parameter(&parameters, "getCreateAccountFee")?
    } else {
        multiply(bandwidth_required, parameter(&parameters, "getTransactionFee")?)?
    };

    let energy_available = remaining(resources.energy_limit, resources.energy_used, "energy")?;
    let caller_energy_required = energy_required - deployer_energy_contribution;
    let energy_shortfall = caller_energy_required.saturating_sub(energy_available);
    let energy_price = if caller_energy_required == 0 {
        0
    } else {
        let price = parameter(&parameters, "getEnergyFee")?;
        // java-tron uses SUN_PER_ENERGY when the dynamic price is zero.
        if price == 0 { 100 } else { price }
    };
    let energy_fee = multiply(energy_shortfall, energy_price)?;
    let fee_limit_exceeded = multiply(caller_energy_required, energy_price)?
        > nonnegative(raw.fee_limit.as_sun(), "fee_limit")?;
    let memo_fee = if raw.memo.is_empty() { 0 } else { parameter(&parameters, "getMemoFee")? };
    let total_burn =
        [bandwidth_fee, energy_fee, activation_fee, memo_fee].into_iter().try_fold(0, add)?;
    let required_balance = add(amount, total_burn)?;
    let balance = nonnegative(sender.balance().as_sun(), "account balance")?;

    Ok(ResourcePreflight {
        activates_recipient,
        bandwidth_required,
        bandwidth_shortfall,
        energy_required,
        deployer_energy_contribution,
        caller_energy_required,
        energy_shortfall,
        bandwidth_fee: trx(bandwidth_fee)?,
        energy_fee: trx(energy_fee)?,
        activation_fee: trx(activation_fee)?,
        memo_fee: trx(memo_fee)?,
        total_burn: trx(total_burn)?,
        trx_balance_shortfall: trx(required_balance.saturating_sub(balance))?,
        fee_limit_exceeded,
    })
}

fn nonnegative(value: i64, field: &str) -> Result<u64> {
    u64::try_from(value).map_err(|_| malformed(format!("negative {field}")))
}

fn remaining(limit: i64, used: i64, resource: &str) -> Result<u64> {
    Ok(nonnegative(limit, resource)?.saturating_sub(nonnegative(used, resource)?))
}

fn parameter(parameters: &HashMap<String, i64>, key: &str) -> Result<u64> {
    let value =
        parameters.get(key).ok_or_else(|| malformed(format!("missing chain parameter {key}")))?;
    nonnegative(*value, key)
}

fn malformed(message: impl Into<String>) -> Error {
    Error::Transport(TransportErrorKind::Malformed(message.into()))
}

fn multiply(value: u64, rate: u64) -> Result<u64> {
    value.checked_mul(rate).ok_or_else(|| malformed("resource estimate overflows"))
}

fn add(left: u64, right: u64) -> Result<u64> {
    left.checked_add(right).ok_or_else(|| malformed("resource estimate overflows"))
}

fn trx(sun: u64) -> Result<Trx> {
    let sun =
        i64::try_from(sun).map_err(|_| malformed("estimated TRX exceeds the supported range"))?;
    Trx::from_sun(sun).map_err(Error::local_usage)
}

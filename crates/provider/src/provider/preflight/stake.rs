//! Stake 2.0 eligibility and principal checks.

use std::collections::HashMap;

use tronz_primitives::{Address, ResourceCode, SUN_PER_TRX, Trx};

use super::{add, malformed, multiply, nonnegative, parameter};
use crate::{Error, Result, TransportErrorKind, TronProvider, types::AccountInfo};

pub(super) enum Stake {
    Freeze(ResourceCode, Trx),
    Unfreeze(ResourceCode, Trx),
    Delegate(ResourceCode, Trx, Address, Option<i64>),
    Reclaim(ResourceCode, Trx, Address),
    Withdraw,
}

impl Stake {
    pub(super) async fn liquid_principal(
        self,
        provider: &(impl TronProvider + ?Sized),
        sender: &AccountInfo,
        parameters: &HashMap<String, i64>,
    ) -> Result<u64> {
        if parameter(parameters, "getUnfreezeDelayDays")? == 0 {
            return Err(unsupported("Stake 2.0 is disabled on this chain".into()));
        }
        let owner = sender.address;
        match self {
            Self::Freeze(resource, amount) => {
                check_stake_resource(resource, parameters)?;
                if amount.as_sun() < SUN_PER_TRX {
                    return Err(Error::local_usage_str("freezing requires at least 1 TRX"));
                }
                return nonnegative(amount.as_sun(), "freeze principal");
            }
            Self::Unfreeze(resource, amount) => {
                check_stake_resource(resource, parameters)?;
                let frozen = sender
                    .frozen_v2
                    .iter()
                    .find(|s| s.resource == resource)
                    .map_or(0, |s| s.amount.as_sun());
                nonnegative(frozen, "frozen balance")?;
                if amount.as_sun() <= 0 || amount.as_sun() > frozen {
                    return Err(Error::local_usage_str(
                        "unfreeze requires a positive amount within available stake",
                    ));
                }
                let slots = provider.get_available_unfreeze_count(owner).await?;
                if nonnegative(slots, "available unfreeze count")? == 0 {
                    return Err(Error::local_usage_str("no available unfreeze slots"));
                }
            }
            Self::Delegate(resource, amount, receiver, lock) => {
                check_delegation(parameters, owner, receiver, resource)?;
                if amount.as_sun() < SUN_PER_TRX {
                    return Err(Error::local_usage_str("delegation requires at least 1 TRX"));
                }
                let maximum = provider.get_can_delegate_max(owner, resource).await?;
                if amount.as_sun() > maximum.as_sun() {
                    return Err(Error::local_usage_str("delegation exceeds available resources"));
                }
                check_receiver(provider, receiver).await?;
                if let Some(period) = lock
                    && let Some(lock_ms) = custom_lock_ms(period, parameters)?
                {
                    let (_, remaining) =
                        delegation_state(provider, owner, receiver, resource).await?;
                    if lock_ms < remaining {
                        return Err(Error::local_usage_str(
                            "delegation would shorten the existing lock",
                        ));
                    }
                }
            }
            Self::Reclaim(resource, amount, receiver) => {
                check_delegation(parameters, owner, receiver, resource)?;
                let (available, _) = delegation_state(provider, owner, receiver, resource).await?;
                if amount.as_sun() <= 0
                    || nonnegative(amount.as_sun(), "reclaim amount")? > available
                {
                    return Err(Error::local_usage_str(
                        "reclaim requires a positive amount within unlocked delegation",
                    ));
                }
            }
            Self::Withdraw => {
                let now = provider.get_now_block().await?.timestamp;
                nonnegative(now, "block timestamp")?;
                let mut mature = 0;
                for entry in &sender.unfrozen_v2 {
                    nonnegative(entry.expire_time_ms, "unfreeze expiry")?;
                    let amount = nonnegative(entry.amount.as_sun(), "unfreeze amount")?;
                    if entry.expire_time_ms <= now {
                        mature = add(mature, amount)?;
                    }
                }
                let available = provider.get_can_withdraw_unfreeze_amount(owner, now).await?;
                if nonnegative(available.as_sun(), "withdrawable balance")? != mature {
                    return Err(malformed("withdrawable balance disagrees with account state"));
                }
                if mature == 0 {
                    return Err(Error::local_usage_str("no matured stake to withdraw"));
                }
                sender.balance().as_sun().checked_add(available.as_sun()).ok_or_else(|| {
                    Error::local_usage_str("withdrawal would overflow account balance")
                })?;
            }
        }
        Ok(0)
    }
}

// DelegateResourceActuator defaults to three days in 3-second blocks. Only
// chains supporting configurable lock periods enforce the remaining lock.
fn custom_lock_ms(period: i64, parameters: &HashMap<String, i64>) -> Result<Option<u64>> {
    const DEFAULT_BLOCKS: u64 = 86_400;
    let limit = parameter(parameters, "getMaxDelegateLockPeriod")?;
    let blocks = if period == 0 { DEFAULT_BLOCKS } else { nonnegative(period, "lock period")? };
    if limit <= DEFAULT_BLOCKS {
        if blocks != DEFAULT_BLOCKS {
            return Err(unsupported("custom lock periods are disabled".into()));
        }
        return Ok(None);
    }
    if blocks > limit {
        return Err(Error::local_usage_str("lock period exceeds chain maximum"));
    }
    multiply(blocks, 3000).map(Some)
}

fn check_stake_resource(resource: ResourceCode, parameters: &HashMap<String, i64>) -> Result<()> {
    if resource == ResourceCode::TronPower
        && parameter(parameters, "getAllowNewResourceModel")? != 1
    {
        return Err(unsupported("TRON Power staking is disabled".into()));
    }
    Ok(())
}

fn check_delegation(
    parameters: &HashMap<String, i64>,
    owner: Address,
    receiver: Address,
    resource: ResourceCode,
) -> Result<()> {
    if parameter(parameters, "getAllowDelegateResource")? != 1 {
        return Err(unsupported("resource delegation is disabled".into()));
    }
    if owner == receiver || resource == ResourceCode::TronPower {
        return Err(Error::local_usage_str(
            "only Bandwidth or Energy may be delegated to another account",
        ));
    }
    Ok(())
}

async fn check_receiver(provider: &(impl TronProvider + ?Sized), receiver: Address) -> Result<()> {
    use crate::proto::AccountType;
    let kind = provider
        .get_account_type(receiver)
        .await?
        .ok_or_else(|| Error::local_usage_str("delegation receiver is not activated"))?;
    match AccountType::try_from(kind) {
        Ok(AccountType::Normal | AccountType::AssetIssue) => Ok(()),
        Ok(AccountType::Contract) => {
            Err(Error::local_usage_str("cannot delegate to a smart contract"))
        }
        Err(_) => Err(malformed("unknown receiver account type")),
    }
}

fn unsupported(message: String) -> Error {
    Error::Transport(TransportErrorKind::Unsupported(message))
}

// Return unlocked sun and the longest remaining lock in milliseconds.
async fn delegation_state(
    provider: &(impl TronProvider + ?Sized),
    owner: Address,
    receiver: Address,
    resource: ResourceCode,
) -> Result<(u64, u64)> {
    let (entries, head) = futures::try_join!(
        provider.get_delegated_resource_v2(owner, receiver),
        provider.get_now_block()
    )?;
    let now = nonnegative(head.timestamp, "block timestamp")?;
    let mut available = 0;
    let mut remaining = 0;
    for entry in entries {
        if entry.from != owner || entry.to != receiver {
            return Err(malformed("unexpected delegation owner or receiver"));
        }
        let (amount, expiry) = match resource {
            ResourceCode::Energy => (entry.energy_amount, entry.energy_expire_time_ms),
            ResourceCode::Bandwidth => (entry.bandwidth_amount, entry.bandwidth_expire_time_ms),
            ResourceCode::TronPower => {
                return Err(Error::local_usage_str("cannot delegate TRON Power"));
            }
        };
        let expiry = nonnegative(expiry, "delegation expiry")?;
        // UnDelegateResourceActuator unlocks only after the expiry timestamp.
        if expiry == 0 || expiry < now {
            available = add(available, nonnegative(amount.as_sun(), "delegated balance")?)?;
        } else {
            remaining = remaining.max(expiry - now);
        }
    }
    Ok((available, remaining))
}

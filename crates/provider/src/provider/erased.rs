//! [`DynProvider`], a type-erased provider.

use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    provider::{RootProvider, TronProvider, contract_map},
    types::{RawTransaction, TransactionRequest},
};

/// A [`TronProvider`] with its concrete type erased.
///
/// Reach for this when a provider has to be stored in a struct, returned from a
/// function, or held in a collection alongside providers stacked differently —
/// anywhere the full filler-and-layer type would have to be spelled out. Cloning
/// is a refcount bump, and every call costs one extra pointer hop.
///
/// Everything a wrapped provider does survives erasure: this type reports the one it
/// holds as its [`inner`](TronProvider::inner), so every call travels down through it
/// rather than around it.
///
/// # Examples
///
/// ```no_run
/// # use tron_provider::{DynProvider, ProviderBuilder, TronProvider};
/// # use tronz_signer::TronWallet;
/// # async fn run(wallet: TronWallet) -> tron_provider::Result<()> {
/// let provider = ProviderBuilder::new().wallet(wallet).connect("grpc.trongrid.io:50051").await?;
///
/// // Two differently-stacked providers, one type.
/// let providers: Vec<DynProvider> = vec![provider.erased()];
/// for p in &providers {
///     let _ = p.get_now_block().await?;
/// }
/// # Ok(()) }
/// ```
#[derive(Clone)]
pub struct DynProvider(Arc<dyn TronProvider>);

impl DynProvider {
    /// Erase a provider's type.
    ///
    /// Same as [`provider.erased()`](TronProvider::erased).
    pub fn new<P: TronProvider>(provider: P) -> Self {
        Self(Arc::new(provider))
    }
}

impl core::fmt::Debug for DynProvider {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("DynProvider").finish()
    }
}

#[async_trait]
impl tronz_contract::ContractReadProvider for DynProvider {
    fn default_caller(&self) -> Option<tronz_primitives::Address> {
        tronz_contract::ContractReadProvider::default_caller(&*self.0)
    }

    async fn call_contract(
        &self,
        params: crate::types::TriggerSmartContract,
    ) -> tronz_contract::Result<crate::types::ConstantCallResult> {
        tronz_contract::ContractReadProvider::call_contract(&*self.0, params).await
    }

    async fn estimate_contract_energy(
        &self,
        params: crate::types::TriggerSmartContract,
    ) -> tronz_contract::Result<i64> {
        tronz_contract::ContractReadProvider::estimate_contract_energy(&*self.0, params).await
    }

    async fn transaction_info(
        &self,
        tx_id: tronz_primitives::TxId,
    ) -> tronz_contract::Result<Option<crate::types::TransactionInfo>> {
        tronz_contract::ContractReadProvider::transaction_info(&*self.0, tx_id).await
    }

    async fn transaction_infos_by_block(
        &self,
        block_num: i64,
    ) -> tronz_contract::Result<Vec<crate::types::TransactionInfo>> {
        tronz_contract::ContractReadProvider::transaction_infos_by_block(&*self.0, block_num).await
    }

    async fn latest_block_number(&self) -> tronz_contract::Result<i64> {
        tronz_contract::ContractReadProvider::latest_block_number(&*self.0).await
    }
}

#[async_trait]
impl tronz_contract::ContractWriteProvider for DynProvider {
    type Pending = crate::PendingTransaction;

    fn signer_address(&self) -> Option<tronz_primitives::Address> {
        TronProvider::signer_address(&*self.0)
    }

    async fn send_transaction(
        &self,
        request: TransactionRequest,
    ) -> tronz_contract::Result<Self::Pending> {
        TronProvider::send_transaction(&*self.0, request)
            .await
            .map_err(contract_map::to_contract_error)
    }

    async fn build_transaction(
        &self,
        request: TransactionRequest,
    ) -> tronz_contract::Result<RawTransaction> {
        TronProvider::build_transaction(&*self.0, request)
            .await
            .map_err(contract_map::to_contract_error)
    }
}

#[async_trait]
impl TronProvider for DynProvider {
    fn root(&self) -> &RootProvider {
        self.0.root()
    }

    fn inner(&self) -> Option<&dyn TronProvider> {
        Some(&*self.0)
    }

    fn erased(self) -> DynProvider {
        self
    }
}

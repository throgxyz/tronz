//! Forward [`ContractReadProvider`](crate::ContractReadProvider) through a field.
//!
//! Layers used to report one `inner_read` hook. The trait now lives in
//! `tron-contract` and has no such hook, so a wrapper implements every read by
//! delegating to the provider it wraps.

/// Implement [`ContractReadProvider`](crate::ContractReadProvider) by forwarding
/// each method to `$field`.
///
/// ```ignore
/// impl_contract_read_forward!(impl[P: TronProvider] Logging<P>, inner);
/// ```
#[doc(hidden)]
#[macro_export]
macro_rules! impl_contract_read_forward {
    (impl[$($generics:tt)*] $ty:ty, $field:tt) => {
        #[async_trait::async_trait]
        impl<$($generics)*> $crate::ContractReadProvider for $ty {
            fn default_caller(&self) -> ::core::option::Option<$crate::__primitives::Address> {
                $crate::ContractReadProvider::default_caller(&self.$field)
            }

            async fn call_contract(
                &self,
                params: $crate::types::TriggerSmartContract,
            ) -> ::core::result::Result<
                $crate::types::ConstantCallResult,
                $crate::ContractError,
            > {
                $crate::ContractReadProvider::call_contract(&self.$field, params).await
            }

            async fn estimate_contract_energy(
                &self,
                params: $crate::types::TriggerSmartContract,
            ) -> ::core::result::Result<i64, $crate::ContractError> {
                $crate::ContractReadProvider::estimate_contract_energy(&self.$field, params).await
            }

            async fn transaction_info(
                &self,
                tx_id: $crate::__primitives::TxId,
            ) -> ::core::result::Result<
                ::core::option::Option<$crate::types::TransactionInfo>,
                $crate::ContractError,
            > {
                $crate::ContractReadProvider::transaction_info(&self.$field, tx_id).await
            }

            async fn transaction_infos_by_block(
                &self,
                block_num: i64,
            ) -> ::core::result::Result<
                ::std::vec::Vec<$crate::types::TransactionInfo>,
                $crate::ContractError,
            > {
                $crate::ContractReadProvider::transaction_infos_by_block(&self.$field, block_num)
                    .await
            }

            async fn latest_block_number(
                &self,
            ) -> ::core::result::Result<i64, $crate::ContractError> {
                $crate::ContractReadProvider::latest_block_number(&self.$field).await
            }
        }
    };
}

use tonic_build::manual::{Builder, Method, Service};

fn main() {
    // Generate the fixture's RPC routes using the published protocol message types.
    let methods = [
        ("get_account", "GetAccount", "Account", "Account"),
        ("get_now_block2", "GetNowBlock2", "EmptyMessage", "BlockExtention"),
        ("get_block_by_num2", "GetBlockByNum2", "NumberMessage", "BlockExtention"),
        ("get_transaction_by_id", "GetTransactionById", "BytesMessage", "Transaction"),
        ("get_transaction_info_by_id", "GetTransactionInfoById", "BytesMessage", "TransactionInfo"),
        (
            "get_transaction_info_by_block_num",
            "GetTransactionInfoByBlockNum",
            "NumberMessage",
            "TransactionInfoList",
        ),
        (
            "get_transaction_count_by_block_num",
            "GetTransactionCountByBlockNum",
            "NumberMessage",
            "NumberMessage",
        ),
        (
            "trigger_constant_contract",
            "TriggerConstantContract",
            "TriggerSmartContract",
            "TransactionExtention",
        ),
        ("estimate_energy", "EstimateEnergy", "TriggerSmartContract", "EstimateEnergyMessage"),
    ];

    let mut service = Service::builder().name("WalletSolidity").package("protocol");
    for (name, route, request, response) in methods {
        let method = Method::builder()
            .name(name)
            .route_name(route)
            .input_type(format!("::tron_rpc_types::proto::{request}"))
            .output_type(format!("::tron_rpc_types::proto::{response}"))
            .codec_path("tonic_prost::ProstCodec")
            .build();
        service = service.method(method);
    }
    Builder::new().build_client(false).compile(&[service.build()]);
}

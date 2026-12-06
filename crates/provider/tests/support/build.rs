use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Generate the test server against the protobuf schema in tron-core so its
    // messages use the same field numbers as the production client.
    let proto_root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../../../tron-core/crates/rpc-types/proto");
    tonic_prost_build::configure().build_client(false).build_server(true).compile_protos(
        &[Path::new("proto/wallet_solidity_test.proto")],
        &[Path::new("proto"), &proto_root.join("tron"), &proto_root],
    )?;
    Ok(())
}

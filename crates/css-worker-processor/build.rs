fn main() -> Result<(), Box<dyn std::error::Error>> {
    tonic_prost_build::configure().compile_protos(
        &[
            "../../proto/content_storage/v1/events.proto",
            "../../proto/content_storage/v1/types.proto",
        ],
        &["../../proto"],
    )?;
    Ok(())
}

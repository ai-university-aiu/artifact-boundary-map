// Module model_assembler: finishes a model summary once a reader has parsed the graph - Purpose: Share the digest, asset, and limit steps between all model readers
// Import the error helpers - Purpose: Report graphs that are too large
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the graph digest functions - Purpose: Fill the digest fields
use crate::graph_digest::{graph_digest_transform, graph_digest_whole};
// Import the model types - Purpose: Build the summary
use crate::model_summary::{GraphOperation, ModelSummary, SignatureSummary};
// Import the limits type - Purpose: Check the node count
use crate::resource_limits::ResourceLimits;
// Import the storage helpers - Purpose: Digest the bytes and find assets
use crate::storage_adapter::{storage_adapter_digest_location, StorageAdapter};
// Define a structure called ParsedModel - Purpose: Carry what a reader parsed into the assembler
pub struct ParsedModel {
    // Field format_name - Purpose: Name the reader that produced it
    pub format_name: String,
    // Field operations - Purpose: The parsed graph operations
    pub operations: Vec<GraphOperation>,
    // Field signatures - Purpose: The parsed signatures
    pub signatures: Vec<SignatureSummary>,
    // Field transformed_column_names - Purpose: Names read from export metadata
    pub transformed_column_names: Vec<String>,
}
// Function model_assembler_assemble takes a parsed model, an adapter, a location, a scope, and limits and returns a finished summary - Purpose: Add byte digest, graph digest, transform digest, and assets
// Define a function called model_assembler_assemble - Purpose: Finish a model summary
pub fn model_assembler_assemble(parsed: ParsedModel, adapter: &dyn StorageAdapter, location: &str, scope: Option<&str>, limits: &ResourceLimits) -> Outcome<ModelSummary> {
    // Conditional block: refuse graphs with too many operations - Purpose: Enforce the node count limit
    // Compare the count with the limit - Purpose: Detect hostile graphs
    if parsed.operations.len() > limits.maximum_node_count {
        // Return a resource_limit_exceeded error - Purpose: Never analyse a graph beyond the limit
        return Err(error_model_new(ErrorKind::ResourceLimitExceeded, &format!("The graph holds {} operations, which is more than the limit of {}.", parsed.operations.len(), limits.maximum_node_count), location, "Raise --maximum_node_count only if you trust this file."));
    }
    // Digest the bytes of the whole artifact - Purpose: Fill byte_digest and size
    let (byte_digest, size_in_bytes) = storage_adapter_digest_location(adapter, location)?;
    // Create an empty list of asset names - Purpose: Collect shipped assets
    let mut asset_files: Vec<String> = Vec::new();
    // Create an empty list of empty assets - Purpose: Collect assets with no bytes
    let mut empty_asset_files: Vec<String> = Vec::new();
    // Conditional block: only folders can hold an assets folder - Purpose: Skip the search for single files
    // Check that the location is a folder - Purpose: Decide whether to list assets
    if adapter.check_is_folder(location) {
        // Loop block: for each file under an assets folder, record its name - Purpose: Know which vocabulary files shipped
        // For each relative path - Purpose: Visit every file
        for relative in adapter.list_files(location)? {
            // Conditional block: keep files that sit under a folder named assets - Purpose: Find vocabulary assets
            // Check the path for an assets folder - Purpose: Detect asset files
            if relative.starts_with("assets/") || relative.contains("/assets/") {
                // Take the file name - Purpose: Match assets by name
                let name = relative.rsplit('/').next().unwrap_or("").to_string();
                // Conditional block: record files with no bytes separately - Purpose: Report empty vocabularies
                // Check for zero size - Purpose: Detect empty assets
                if adapter.read_size(&format!("{}/{}", location.trim_end_matches('/'), relative))? == 0 {
                    // Add the name to the empty list - Purpose: Report it later
                    empty_asset_files.push(name.clone());
                }
                // Add the name to the asset list - Purpose: Record it as shipped
                asset_files.push(name);
            }
        }
    }
    // Compute the whole graph digest - Purpose: Fill graph_digest
    let graph_digest = graph_digest_whole(&parsed.operations, &parsed.signatures, limits)?;
    // Compute the transform digest - Purpose: Fill transform_digest
    let transform_digest = graph_digest_transform(&parsed.operations, &parsed.signatures, scope, limits)?;
    // Return the finished summary - Purpose: Hand the full description to the caller
    Ok(ModelSummary { format_name: parsed.format_name, operations: parsed.operations, signatures: parsed.signatures, asset_files, empty_asset_files, transformed_column_names: parsed.transformed_column_names, byte_digest, graph_digest, transform_digest, size_in_bytes })
}

// Module transform_function_reader: reads a tf.transform export - Purpose: Hide the export layout, its asset folder, and its metadata
// Import the declaration reader - Purpose: Accept declared pipelines as the training artifact
use crate::artifact_declaration_reader::artifact_declaration_reader_read_declaration;
// Import the result type - Purpose: Return failures in the shared form
use crate::error_model::Outcome;
// Import the summary type - Purpose: Return the same description as other readers
use crate::model_summary::ModelSummary;
// Import the ONNX reader - Purpose: Accept an ONNX file as the training transform
use crate::onnx_model_reader::onnx_model_reader_read_onnx_model;
// Import the limits type - Purpose: Bound sizes
use crate::resource_limits::ResourceLimits;
// Import the SavedModel reader - Purpose: Read the transform graph
use crate::saved_model_reader::saved_model_reader_read_saved_model;
// Import the storage helpers - Purpose: Digest the whole export and read metadata
use crate::storage_adapter::{storage_adapter_digest_location, storage_adapter_read_bytes, StorageAdapter};
// Function transform_function_reader_metadata_names takes the text of a schema.pbtxt file and returns the feature names in it - Purpose: Learn the transformed column names from export metadata
// Define a function called transform_function_reader_metadata_names - Purpose: Scan the metadata text
fn transform_function_reader_metadata_names(text: &str) -> Vec<String> {
    // Collect every name field - Purpose: The metadata lists one name per feature
    let mut names: Vec<String> = text.lines().filter_map(|line| line.trim().strip_prefix("name: \"").and_then(|rest| rest.strip_suffix('"')).map(|name| name.to_string())).collect();
    // Sort the names - Purpose: Keep output deterministic
    names.sort();
    // Remove duplicates - Purpose: List each name once
    names.dedup();
    // Return the names - Purpose: Hand them to the caller
    names
}
// Function transform_function_reader_read_transform_function takes an adapter, a location, and limits and returns a model summary of the export - Purpose: The public entry for reading a tf.transform export
// Define a function called transform_function_reader_read_transform_function - Purpose: Read the training transform
pub fn transform_function_reader_read_transform_function(adapter: &dyn StorageAdapter, location: &str, limits: &ResourceLimits) -> Outcome<ModelSummary> {
    // Conditional block: an ONNX file is read by the ONNX reader without a scope - Purpose: Support training transforms exported as ONNX
    // Check the file extension - Purpose: Detect an ONNX transform
    if location.ends_with(".onnx") {
        // Return the ONNX reading - Purpose: Reuse the ONNX reader
        return onnx_model_reader_read_onnx_model(adapter, location, None, limits);
    }
    // Conditional block: a YAML or JSON file is an artifact declaration, whose declared digest stands for the transform - Purpose: Support pipelines from scikit-learn, Spark, and dbt as the training artifact
    // Check the file extension - Purpose: Detect a declaration
    if location.ends_with(".yaml") || location.ends_with(".yml") || location.ends_with(".json") {
        // Return the declaration reading - Purpose: Reuse the declaration reader
        return artifact_declaration_reader_read_declaration(adapter, location, "transform_features_layer");
    }
    // Take the location without a trailing slash - Purpose: Join paths cleanly
    let root = location.trim_end_matches('/');
    // Find the transform function folder - Purpose: Accept the export root or the function folder
    let function_location = if adapter.check_exists(&format!("{}/transform_fn/saved_model.pb", root)) { format!("{}/transform_fn", root) } else { root.to_string() };
    // Read the transform graph without a scope - Purpose: Every non-input operation is part of the transform
    let mut summary = saved_model_reader_read_saved_model(adapter, &function_location, None, limits)?;
    // Conditional block: when the export root holds more than the function folder, digest the whole export - Purpose: Include assets and metadata in the byte digest
    // Compare the locations - Purpose: Detect an export root
    if function_location != root {
        // Digest the whole export - Purpose: Bind metadata and assets into the fingerprint
        let (digest, size) = storage_adapter_digest_location(adapter, root)?;
        // Store the digest - Purpose: Report it in the artifact record
        summary.byte_digest = digest;
        // Store the size - Purpose: Report it in the artifact record
        summary.size_in_bytes = size;
        // Name the metadata file - Purpose: Read the transformed column names
        let metadata_location = format!("{}/transformed_metadata/schema.pbtxt", root);
        // Conditional block: read the metadata only when it exists - Purpose: Metadata is optional
        // Check that the file exists - Purpose: Detect metadata
        if adapter.check_exists(&metadata_location) {
            // Read the file - Purpose: Get its text
            let bytes = storage_adapter_read_bytes(adapter, &metadata_location, 4 * 1024 * 1024)?;
            // Store the feature names - Purpose: Report transformed columns
            summary.transformed_column_names = transform_function_reader_metadata_names(&String::from_utf8_lossy(&bytes));
        }
    }
    // Return the summary - Purpose: Hand it to the caller
    Ok(summary)
}

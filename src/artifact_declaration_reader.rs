// Module artifact_declaration_reader: reads declarations for pipelines made with scikit-learn, Spark, or dbt - Purpose: Keep the open source path complete without TensorFlow
// Import the document parser - Purpose: Read YAML and JSON alike
use crate::boundary_contract::boundary_contract_parse_text;
// Import the byte digest function - Purpose: Fingerprint the declaration file
use crate::content_digest::content_digest_of_bytes;
// Import the error helpers - Purpose: Report bad declarations
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the model types - Purpose: Describe the declared pipeline as a model summary
use crate::model_summary::{GraphOperation, ModelSummary, SignatureSummary};
// Import the validator - Purpose: Check the declaration shape
use crate::schema_catalog::schema_catalog_validate_document;
// Import the storage helpers - Purpose: Read the file
use crate::storage_adapter::{storage_adapter_read_bytes, StorageAdapter};
// Import the ordered map - Purpose: Hold attributes
use std::collections::BTreeMap;
// Function artifact_declaration_reader_read_declaration takes an adapter, a location, and a scope and returns a model summary - Purpose: The public entry for reading a declaration
// Define a function called artifact_declaration_reader_read_declaration - Purpose: Read one declaration
pub fn artifact_declaration_reader_read_declaration(adapter: &dyn StorageAdapter, location: &str, scope: &str) -> Outcome<ModelSummary> {
    // Read the file with a four megabyte limit - Purpose: Declarations are small
    let bytes = storage_adapter_read_bytes(adapter, location, 4 * 1024 * 1024)?;
    // Parse the document - Purpose: Turn it into a value
    let document = boundary_contract_parse_text(&String::from_utf8_lossy(&bytes)).map_err(|failure| error_model_new(ErrorKind::InputUnreadable, &format!("The artifact declaration could not be read: {}.", failure), location, "Check the punctuation of the declaration."))?;
    // Validate the declaration - Purpose: Find missing fields
    let problems = schema_catalog_validate_document(&document, "artifact_declaration");
    // Conditional block: any problem is a schema violation - Purpose: Never trust a half-written declaration
    // Check for problems - Purpose: Detect a bad declaration
    if !problems.is_empty() {
        // Return a schema_violation error - Purpose: Tell the reader what to fix
        return Err(error_model_new(ErrorKind::SchemaViolation, &format!("The artifact declaration does not follow its schema. {}", problems.iter().take(3).cloned().collect::<Vec<String>>().join(" ")), location, "Run print_schema with the name artifact_declaration."));
    }
    // Define a helper that reads a text field - Purpose: Keep the mapping short
    let text_of = |key: &str| document[key].as_str().unwrap_or("").to_string();
    // Collect the raw column names - Purpose: Know the pipeline inputs
    let columns: Vec<String> = document["raw_column_names"].as_array().cloned().unwrap_or_default().iter().filter_map(|item| item.as_str().map(|text| text.to_string())).collect();
    // Create one input operation per raw column - Purpose: Model the raw inputs
    let mut operations: Vec<GraphOperation> = columns.iter().map(|column| GraphOperation { name: column.clone(), op_type: "Placeholder".to_string(), inputs: vec![], attributes: BTreeMap::new() }).collect();
    // Create an empty attribute map - Purpose: Record the frozen artifact name
    let mut attributes: BTreeMap<String, String> = BTreeMap::new();
    // Store the name - Purpose: Keep the declared name in the graph
    attributes.insert("frozen_artifact_name".to_string(), text_of("frozen_artifact_name"));
    // Add one operation that stands for the frozen pipeline and reads every raw column - Purpose: Show the raw columns passing through the declared frozen transform
    operations.push(GraphOperation { name: format!("{}/frozen_pipeline", scope), op_type: "DeclaredFrozenPipeline".to_string(), inputs: columns.clone(), attributes });
    // Create one signature holding the raw columns - Purpose: Let the gates see the inputs
    let signature = SignatureSummary { name: "declared".to_string(), inputs: columns.iter().map(|column| (column.clone(), column.clone())).collect(), outputs: vec![] };
    // Take the declared digest - Purpose: Compare it with training
    let digest = text_of("frozen_artifact_digest");
    // Return the summary with the declared digest as the transform digest - Purpose: The tool cannot see inside the pipeline, so it compares the declared digest
    Ok(ModelSummary { format_name: format!("{}_declaration", text_of("declaration_format")), operations, signatures: vec![signature], asset_files: vec![], empty_asset_files: vec![], transformed_column_names: document["transformed_column_names"].as_array().cloned().unwrap_or_default().iter().filter_map(|item| item.as_str().map(|text| text.to_string())).collect(), byte_digest: content_digest_of_bytes(&bytes), graph_digest: digest.clone(), transform_digest: Some(digest), size_in_bytes: bytes.len() as u64 })
}

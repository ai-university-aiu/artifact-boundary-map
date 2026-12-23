// Module initialize_contract_command: runs the initialize_contract command - Purpose: Write a draft contract from an inspection, marked so that a human must review it
// Import the inspection function - Purpose: Learn the raw columns
use crate::boundary_graph::boundary_graph_inspect_artifacts;
// Import the contract record - Purpose: Write the draft
use crate::boundary_types::BoundaryContract;
// Import the command line helpers - Purpose: Read flags and write output
use crate::command_line::{command_line_emit, command_line_limits, command_line_required, Flags, OutputSink};
// Import the error helpers - Purpose: Report an existing output file
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the adapter chooser - Purpose: Refuse cloud locations with no adapter
use crate::storage_adapter::storage_adapter_choose_adapter;
// Function initialize_contract_command_run takes flags and a sink and returns the exit code - Purpose: Implement the command
// Define a function called initialize_contract_command_run - Purpose: Run initialize_contract
pub fn initialize_contract_command_run(flags: &Flags, sink: &dyn OutputSink) -> Outcome<i32> {
    // Read the output location - Purpose: Know where to write
    let output = command_line_required(flags, "output")?;
    // Choose the adapter for the output location, which refuses cloud forms that are not built - Purpose: Check for an existing file on the right platform, local or cloud
    let output_adapter = storage_adapter_choose_adapter(&output)?;
    // Conditional block: never replace a file unless asked - Purpose: Protect reviewed contracts
    // Check for an existing file without the flag - Purpose: Detect the risk
    if output_adapter.check_exists(&output) && !flags.contains_key("overwrite") {
        // Return an error - Purpose: Exit with code two
        return Err(error_model_new(ErrorKind::InputUnreadable, "The output file already exists and --overwrite was not given, so it was left alone.", &output, "Choose a new file name or add --overwrite."));
    }
    // Read the model location - Purpose: Learn the raw columns
    let saved_model = command_line_required(flags, "saved_model")?;
    // Take the scope name - Purpose: Find the embedded transform
    let scope = flags.get("transform_scope_name").cloned().unwrap_or_else(|| "transform_features_layer".to_string());
    // Start the item list with the model - Purpose: Inspect it
    let mut items = vec![("saved_model".to_string(), saved_model.clone())];
    // Conditional block: a transform function is inspected too when given - Purpose: Pin its digest
    // Check for the flag - Purpose: Add the item
    if let Some(location) = flags.get("transform_function") {
        // Add the item - Purpose: Inspect it
        items.push(("transform_function".to_string(), location.clone()));
    }
    // Choose the adapter - Purpose: Read the artifacts
    let adapter = storage_adapter_choose_adapter(&saved_model)?;
    // Inspect the artifacts - Purpose: Learn the signatures and digests
    let (graph, _records) = boundary_graph_inspect_artifacts(&*adapter, &items, &scope, &command_line_limits(flags)?)?;
    // Take the first signature - Purpose: Name the raw columns after its inputs
    let first_signature = graph.signatures.first().cloned();
    // Take the transform digest of the best source - Purpose: Pin the draft to what was found
    let digest = graph.transform_summaries.iter().find(|summary| summary.artifact_identifier == if flags.contains_key("transform_function") { "transform_function" } else { "saved_model" }).map(|summary| summary.transform_digest.clone()).unwrap_or_default();
    // Build the draft contract naming every signature input as a raw column - Purpose: Give the reviewer a starting point
    let contract = BoundaryContract { contract_identifier: "draft_contract".to_string(), model_signature: first_signature.as_ref().map(|signature| signature.signature_name.clone()).unwrap_or_default(), expected_input_stage: "raw_bytes".to_string(), state_policy: "frozen_only".to_string(), required_artifact_location: flags.get("transform_function").cloned().unwrap_or(saved_model), required_artifact_digest: digest, raw_column_names: first_signature.map(|signature| signature.input_names).unwrap_or_default(), transformed_column_names: vec![], client_transforms: vec![], waivers: vec![], extra_vocabulary_assets: vec![], transform_scope_name: scope, draft: true };
    // Write the draft file - Purpose: Deliver the result
    command_line_emit(&format!("{}\n", serde_json::to_string_pretty(&serde_json::to_value(&contract).unwrap_or_default()).unwrap_or_default()), Some(&output), sink)?;
    // Return zero - Purpose: The draft was written
    Ok(0)
}

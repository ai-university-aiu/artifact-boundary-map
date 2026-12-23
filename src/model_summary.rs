// Module model_summary: the common description of a model that every reader produces - Purpose: Let the gates work the same on TensorFlow, ONNX, and declared pipelines
// Import ordered maps and sets - Purpose: Keep every listing sorted and deterministic
use std::collections::{BTreeMap, BTreeSet};
// Derive debug printing and cloning - Purpose: Let tests print and copy operations
#[derive(Debug, Clone)]
// Define a structure called GraphOperation - Purpose: Describe one operation of a model graph
pub struct GraphOperation {
    // Field name - Purpose: The unique operation name
    pub name: String,
    // Field op_type - Purpose: The kind of operation such as Mean or Placeholder
    pub op_type: String,
    // Field inputs - Purpose: Names of the operations whose results this one reads
    pub inputs: Vec<String>,
    // Field attributes - Purpose: Normalized settings of the operation, as sorted text
    pub attributes: BTreeMap<String, String>,
}
// Derive debug printing and cloning - Purpose: Let tests print and copy signatures
#[derive(Debug, Clone)]
// Define a structure called SignatureSummary - Purpose: Describe one named set of inputs and outputs
pub struct SignatureSummary {
    // Field name - Purpose: The signature name such as serving_default
    pub name: String,
    // Field inputs - Purpose: Pairs of logical input name and the operation that receives it
    pub inputs: Vec<(String, String)>,
    // Field outputs - Purpose: Pairs of logical output name and the operation that produces it
    pub outputs: Vec<(String, String)>,
}
// Derive debug printing and cloning - Purpose: Let tests print and copy summaries
#[derive(Debug, Clone)]
// Define a structure called ModelSummary - Purpose: Everything the gates need to know about one model artifact
pub struct ModelSummary {
    // Field format_name - Purpose: Say which reader produced this summary
    pub format_name: String,
    // Field operations - Purpose: Every operation of the graph
    pub operations: Vec<GraphOperation>,
    // Field signatures - Purpose: Every signature the model offers
    pub signatures: Vec<SignatureSummary>,
    // Field asset_files - Purpose: Names of asset files shipped with the model
    pub asset_files: Vec<String>,
    // Field empty_asset_files - Purpose: Asset files that exist but hold no bytes
    pub empty_asset_files: Vec<String>,
    // Field transformed_column_names - Purpose: Column names read from export metadata, when present
    pub transformed_column_names: Vec<String>,
    // Field byte_digest - Purpose: Digest of the exact bytes of the artifact
    pub byte_digest: String,
    // Field graph_digest - Purpose: Digest of the canonical graph
    pub graph_digest: String,
    // Field transform_digest - Purpose: Digest of the embedded or exported transform, when there is one
    pub transform_digest: Option<String>,
    // Field size_in_bytes - Purpose: Size of the artifact
    pub size_in_bytes: u64,
}
// Function model_summary_consumers takes a summary and returns a map from each operation to the operations that read it - Purpose: Walk forward through the graph
// Define a function called model_summary_consumers - Purpose: Build the forward edges once
pub fn model_summary_consumers(summary: &ModelSummary) -> BTreeMap<String, Vec<String>> {
    // Create an empty map - Purpose: Collect forward edges
    let mut consumers: BTreeMap<String, Vec<String>> = BTreeMap::new();
    // Loop block: for each operation, register it as a consumer of each of its inputs - Purpose: Invert the input lists
    // For each operation - Purpose: Visit every operation
    for operation in &summary.operations {
        // For each input name - Purpose: Register the consumer
        for input in &operation.inputs {
            // Add this operation under the input - Purpose: Record the forward edge
            consumers.entry(input.clone()).or_default().push(operation.name.clone());
        }
    }
    // Return the map - Purpose: Hand the forward edges to the caller
    consumers
}
// Function model_summary_reachable_from takes a summary and a start name and returns every operation reachable going forward, excluding the start - Purpose: Find what an input can influence
// Define a function called model_summary_reachable_from - Purpose: Trace an input to the model
pub fn model_summary_reachable_from(summary: &ModelSummary, start: &str) -> BTreeSet<String> {
    // Build the forward edges - Purpose: Know each operation's readers
    let consumers = model_summary_consumers(summary);
    // Create an empty set - Purpose: Remember visited operations
    let mut reached: BTreeSet<String> = BTreeSet::new();
    // Create a work list holding the start - Purpose: Drive the search
    let mut pending: Vec<String> = vec![start.to_string()];
    // Loop block: while work remains, visit the readers of the next operation - Purpose: Explore the graph without recursion
    // Take the next name - Purpose: Continue the search
    while let Some(current) = pending.pop() {
        // Loop block: for each reader not yet reached, add it - Purpose: Visit each operation once
        // For each reader - Purpose: Follow the forward edge
        for reader in consumers.get(&current).cloned().unwrap_or_default() {
            // Conditional block: only new operations are queued - Purpose: Avoid endless loops in cyclic graphs
            // Add the reader and check it was new - Purpose: Visit each operation once
            if reached.insert(reader.clone()) {
                // Queue the reader - Purpose: Explore its readers next
                pending.push(reader);
            }
        }
    }
    // Return the reached set - Purpose: Hand the answer to the caller
    reached
}
// Function model_summary_ancestors takes a summary and a name and returns every operation the named one depends on, excluding itself - Purpose: Find what a statistic is computed from
// Define a function called model_summary_ancestors - Purpose: Trace a value back to its sources
pub fn model_summary_ancestors(summary: &ModelSummary, start: &str) -> BTreeSet<String> {
    // Index operations by name - Purpose: Look inputs up quickly
    let by_name: BTreeMap<&str, &GraphOperation> = summary.operations.iter().map(|operation| (operation.name.as_str(), operation)).collect();
    // Create an empty set - Purpose: Remember visited operations
    let mut reached: BTreeSet<String> = BTreeSet::new();
    // Create a work list holding the start - Purpose: Drive the search
    let mut pending: Vec<String> = vec![start.to_string()];
    // Loop block: while work remains, visit the inputs of the next operation - Purpose: Explore backward without recursion
    // Take the next name - Purpose: Continue the search
    while let Some(current) = pending.pop() {
        // Loop block: for each input not yet reached, add it - Purpose: Visit each operation once
        // For each input of the operation - Purpose: Follow the backward edge
        for input in by_name.get(current.as_str()).map(|operation| operation.inputs.clone()).unwrap_or_default() {
            // Conditional block: only new operations are queued - Purpose: Avoid endless loops in cyclic graphs
            // Add the input and check it was new - Purpose: Visit each operation once
            if reached.insert(input.clone()) {
                // Queue the input - Purpose: Explore its inputs next
                pending.push(input);
            }
        }
    }
    // Return the reached set - Purpose: Hand the answer to the caller
    reached
}
// Function model_summary_in_scope takes an operation name and a scope name and says whether the operation is inside the embedded transform - Purpose: Define the frozen transform region by name scope
// Define a function called model_summary_in_scope - Purpose: Test membership in the transform scope
pub fn model_summary_in_scope(operation_name: &str, scope_name: &str) -> bool {
    // Return whether the name starts with the scope and a slash - Purpose: Follow the name scope convention of TensorFlow
    operation_name.starts_with(&format!("{}/", scope_name))
}
// Function model_summary_find_operation takes a summary and a name and returns the operation or none - Purpose: Look an operation up by name
// Define a function called model_summary_find_operation - Purpose: Find one operation
pub fn model_summary_find_operation<'a>(summary: &'a ModelSummary, name: &str) -> Option<&'a GraphOperation> {
    // Return the first operation with the name - Purpose: Names are unique so the first is the one
    summary.operations.iter().find(|operation| operation.name == name)
}

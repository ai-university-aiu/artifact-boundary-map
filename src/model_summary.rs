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
// Define the constant list of operations that read only the shape of their input - Purpose: A shape carries none of the raw value
pub const MODEL_SUMMARY_SHAPE_ONLY: [&str; 6] = ["Shape", "ShapeN", "Size", "Rank", "ZerosLike", "OnesLike"];
// Define the constant list of operations that hand on or rearrange values without changing them - Purpose: A raw value that only passes through these is still raw
const MODEL_SUMMARY_VALUE_KEEPING: [&str; 28] = ["Identity", "IdentityN", "StopGradient", "PlaceholderWithDefault", "Snapshot", "Cast", "CastLike", "Reshape", "ExpandDims", "Squeeze", "Unsqueeze", "Flatten", "Concat", "ConcatV2", "Pack", "Unpack", "Split", "SplitV", "Transpose", "StridedSlice", "Slice", "Tile", "Gather", "GatherV2", "GatherNd", "GatherElements", "Pad", "PadV2"];
// Define the constant list of operations that hold or apply a learned model - Purpose: A raw value that arrives here has reached the model
const MODEL_SUMMARY_MODEL_OPERATIONS: [&str; 25] = ["MatMul", "BatchMatMul", "BatchMatMulV2", "_FusedMatMul", "SparseMatMul", "SparseTensorDenseMatMul", "MatMulInteger", "Gemm", "Einsum", "Conv", "ConvTranspose", "Conv2D", "Conv3D", "DepthwiseConv2dNative", "RNN", "LSTM", "GRU", "LinearClassifier", "LinearRegressor", "SVMClassifier", "SVMRegressor", "TreeEnsembleClassifier", "TreeEnsembleRegressor", "PartitionedCall", "StatefulPartitionedCall"];
// Function model_summary_is_identity_arithmetic takes a summary, an operation, and the name the value arrived under and returns whether the operation leaves the value unchanged - Purpose: Tell apart a stateless computation that truly changes the value from one, such as adding zero, that does not
// Define a function called model_summary_is_identity_arithmetic - Purpose: Catch an arithmetic operation that carries the raw value forward unchanged
fn model_summary_is_identity_arithmetic(summary: &ModelSummary, operation: &GraphOperation, current: &str) -> bool {
    // Name the value that leaves every such operation unchanged - Purpose: Zero for addition and subtraction, one for multiplication and division
    let identity = match operation.op_type.as_str() { "Add" | "Sub" => 0.0_f64, "Mul" | "Div" => 1.0_f64, _ => return false };
    // Require exactly two operands - Purpose: A third input changes what the operation computes
    if operation.inputs.len() != 2 { return false; }
    // Require the raw value to be the first operand of subtraction or division - Purpose: Zero minus a value, or one divided by a value, is not that value
    if matches!(operation.op_type.as_str(), "Sub" | "Div") && operation.inputs.first().map(String::as_str) != Some(current) { return false; }
    // Find the other operand - Purpose: It should be the constant
    let Some(other) = operation.inputs.iter().find(|name| name.as_str() != current) else { return false };
    // Look the other operand up - Purpose: Read what it holds
    let Some(constant) = model_summary_find_operation(summary, other) else { return false };
    // Require a constant with no value hidden behind an empty flag - Purpose: An empty tensor states nothing about its values
    if constant.op_type != "Const" || constant.attributes.get("_empty").map(String::as_str) == Some("true") { return false; }
    // Read its floating-point numbers - Purpose: Every one must equal the identity value
    let floats = constant.attributes.get("value_floats").map(String::as_str).unwrap_or_default();
    // Parse them - Purpose: Text to numbers
    let values: Vec<f64> = floats.split(',').filter(|text| !text.is_empty()).filter_map(|text| text.parse().ok()).collect();
    // Decide when the constant carried floating-point numbers - Purpose: At least one number, and every one equal to the identity value
    if !values.is_empty() { return values.iter().all(|value| *value == identity); }
    // Fall back to the constant's whole numbers - Purpose: An integer-typed zero or one is still an identity value
    let integers = constant.attributes.get("value_integers").map(String::as_str).unwrap_or_default();
    // Parse them - Purpose: Text to whole numbers
    let whole_values: Vec<i64> = integers.split(',').filter(|text| !text.is_empty()).filter_map(|text| text.parse().ok()).collect();
    // Decide when the constant carried whole numbers instead - Purpose: At least one number, and every one equal to the identity value
    !whole_values.is_empty() && whole_values.iter().all(|value| *value as f64 == identity)
}
// Function model_summary_around_scope takes a summary, a start name, the outputs, a scope, and a permission flag and returns a path that avoids the scope, if one exists - Purpose: Find a partial raw bypass
// Define a function called model_summary_around_scope - Purpose: Search for a way around the transform
pub fn model_summary_around_scope(summary: &ModelSummary, start: &str, outputs: &[(String, String)], scope_name: &str, stateless_allowed: bool) -> Option<Vec<String>> {
    // Build the forward edges - Purpose: Know each operation's readers
    let consumers = model_summary_consumers(summary);
    // Create a set of visited names holding the start - Purpose: Visit each operation once
    let mut visited: BTreeSet<String> = BTreeSet::from([start.to_string()]);
    // Create a work list of paths holding the start - Purpose: Remember how each operation was reached
    let mut pending: Vec<Vec<String>> = vec![vec![start.to_string()]];
    // Loop block: extend one path at a time - Purpose: Explore without recursion
    // Take the next path - Purpose: Continue the search
    while let Some(path) = pending.pop() {
        // Name the end of the path - Purpose: Judge where it stands
        let current = path.last().cloned().unwrap_or_default();
        // Take the readers of the end - Purpose: Know where the value goes next
        let readers = consumers.get(&current).cloned().unwrap_or_default();
        // Check for an output, or a dead end when the signature lists no output - Purpose: The value has left the model
        if outputs.iter().any(|output| output.1 == current) || (outputs.is_empty() && readers.is_empty()) {
            // Return the path - Purpose: Show the way around
            return Some(path);
        }
        // Loop block: follow each reader that stays outside the transform and keeps the value - Purpose: Only values count
        // For each reader - Purpose: Follow the forward edge
        for reader in readers {
            // Look the reader up - Purpose: Learn its type
            let Some(operation) = model_summary_find_operation(summary, &reader) else { continue };
            // Check for the transform and for shape readers - Purpose: Neither carries the raw value around the transform
            if model_summary_in_scope(&reader, scope_name) || MODEL_SUMMARY_SHAPE_ONLY.contains(&operation.op_type.as_str()) {
                // Move to the next reader - Purpose: This way is closed
                continue;
            }
            // Extend the path - Purpose: Record the step
            let mut longer = path.clone();
            // Add the reader - Purpose: Record the step
            longer.push(reader.clone());
            // Check the permission to compute outside the transform - Purpose: Apply the state policy
            if stateless_allowed {
                // Check whether a gather takes the value as its indices - Purpose: That is an embedding lookup inside the model
                let looked_up = operation.op_type.contains("Gather") && operation.inputs.first() != Some(&current);
                // Check for a model operation - Purpose: The raw value has reached the model
                if looked_up || MODEL_SUMMARY_MODEL_OPERATIONS.contains(&operation.op_type.as_str()) {
                    // Return the path - Purpose: Show the way around
                    return Some(longer);
                }
                // Check for a permitted computation that is not an output - Purpose: The policy allows the computed value
                if !MODEL_SUMMARY_VALUE_KEEPING.contains(&operation.op_type.as_str()) && !model_summary_is_identity_arithmetic(summary, operation, &current) {
                    // Move to the next reader - Purpose: This way is permitted
                    continue;
                }
            }
            // Queue the longer path when the reader is new - Purpose: Avoid endless loops in cyclic graphs
            if visited.insert(reader) {
                // Queue the path - Purpose: Explore it later
                pending.push(longer);
            }
        }
    }
    // Return none - Purpose: Every way passes through the transform or is permitted
    None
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

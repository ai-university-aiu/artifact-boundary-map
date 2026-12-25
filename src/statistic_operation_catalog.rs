// Module statistic_operation_catalog: the table of graph operations that carry a statistic - Purpose: Say which operations are statistics and where each one gets its numbers
// Import the statistic record - Purpose: Return findings in the report type
use crate::boundary_types::StatisticOperation;
// Import the model helpers - Purpose: Trace where values come from
use crate::model_summary::{model_summary_ancestors, model_summary_find_operation, GraphOperation, ModelSummary};
// Import the ordered set - Purpose: Keep listings sorted
use std::collections::BTreeSet;
// Table of operation names, their statistic kind, and their class - Purpose: Hold the whole catalog in one place so it can grow as real exports are tested
// Create a constant table called CATALOG - Purpose: List every known statistic operation
const CATALOG: [(&str, &str, &str); 11] = [
    // Row for TensorFlow Mean - Purpose: An average over chosen axes
    ("Mean", "mean", "reduction"),
    // Row for TensorFlow Max - Purpose: A maximum over chosen axes
    ("Max", "maximum", "reduction"),
    // Row for TensorFlow Min - Purpose: A minimum over chosen axes
    ("Min", "minimum", "reduction"),
    // Row for ONNX ReduceMean - Purpose: An average over chosen axes
    ("ReduceMean", "mean", "reduction"),
    // Row for ONNX ReduceMax - Purpose: A maximum over chosen axes
    ("ReduceMax", "maximum", "reduction"),
    // Row for ONNX ReduceMin - Purpose: A minimum over chosen axes
    ("ReduceMin", "minimum", "reduction"),
    // Row for ONNX MeanVarianceNormalization - Purpose: Normalizes with statistics of the data it receives
    ("MeanVarianceNormalization", "variance", "normalization"),
    // Row for TensorFlow FusedBatchNormV3 - Purpose: Uses batch statistics when in training mode
    ("FusedBatchNormV3", "variance", "batch_normalization"),
    // Row for ONNX BatchNormalization - Purpose: Uses batch statistics when in training mode
    ("BatchNormalization", "variance", "batch_normalization"),
    // Row for TensorFlow LookupTableFindV2 - Purpose: Maps words to numbers using a word list
    ("LookupTableFindV2", "vocabulary", "lookup"),
    // Row for TensorFlow Bucketize - Purpose: Splits values at fixed cut points
    ("Bucketize", "quantiles", "bucketize"),
];
// Function statistic_operation_catalog_axes takes a summary and a reduction and returns the axes it reduces, or none when they cannot be read - Purpose: Learn whether a reduction runs over the batch axis
// Define a function called statistic_operation_catalog_axes - Purpose: Read the reduction axes
fn statistic_operation_catalog_axes(summary: &ModelSummary, operation: &GraphOperation) -> Option<Vec<i64>> {
    // Conditional block: an explicit axes attribute is used when present - Purpose: Support ONNX style reductions
    // Look for the attribute - Purpose: Prefer explicit axes
    if let Some(text) = operation.attributes.get("axes") {
        // Return the parsed numbers - Purpose: Use the declared axes
        return Some(text.split(',').filter_map(|piece| piece.parse().ok()).collect());
    }
    // Learn whether this is an ONNX model - Purpose: ONNX gives an absent or empty list its own meaning
    let is_onnx = summary.format_name == "onnx";
    // Conditional block: an ONNX reduction with no axes reduces every axis - Purpose: That includes the batch axis
    // Check for a missing second input - Purpose: Return the empty list that stands for every axis
    if is_onnx && operation.inputs.len() < 2 { return Some(Vec::new()); }
    // Find the operation that supplies the axes - Purpose: TensorFlow and ONNX pass axes as a second input
    let axes_operation = model_summary_find_operation(summary, operation.inputs.get(1)?)?;
    // Conditional block: only constant operations with integer values can be read - Purpose: Never guess an axis that is computed at serving time
    // Check that the axes operation is a constant - Purpose: Detect computed axes
    if axes_operation.op_type != "Const" && !(is_onnx && axes_operation.op_type == "Constant") {
        // Return none - Purpose: Report that the axes cannot be read
        return None;
    }
    // Take the integer text - Purpose: Read the constant values
    let text = axes_operation.attributes.get("value_integers").or_else(|| axes_operation.attributes.get("_value_integers"))?;
    // Parse the integers - Purpose: Read the axes
    let list: Vec<i64> = text.split(',').filter_map(|piece| piece.parse().ok()).collect();
    // Conditional block: an ONNX list with no digits counts as empty only when the tensor says it holds nothing - Purpose: Data kept elsewhere stays unknown
    // Check for unread data - Purpose: Never guess an axis
    if is_onnx && list.is_empty() && !axes_operation.attributes.contains_key("_empty") { return None; }
    // Return the parsed integers - Purpose: Hand the axes to the caller
    Some(list)
}
// Function statistic_operation_catalog_find_source takes a summary and an operation and returns the statistic finding or none when the operation holds no statistic - Purpose: Decide where an operation gets its statistic from
// Define a function called statistic_operation_catalog_find_source - Purpose: Classify one operation
pub fn statistic_operation_catalog_find_source(summary: &ModelSummary, operation: &GraphOperation) -> Option<StatisticOperation> {
    // Look the operation up in the catalog - Purpose: Ignore operations that carry no statistic
    let (_, kind, class) = CATALOG.iter().find(|row| row.0 == operation.op_type)?;
    // Conditional block: ONNX Mean, Max, and Min combine tensors element by element - Purpose: Only TensorFlow uses these names for reductions
    // Check for the shared names - Purpose: A clamp is not a statistic
    if summary.format_name == "onnx" && matches!(operation.op_type.as_str(), "Mean" | "Max" | "Min") { return None; }
    // Define a helper that builds a finding - Purpose: Keep the cases short
    let make = |source: &str, reference: &str| Some(StatisticOperation { operation_name: operation.name.clone(), statistic_kind: kind.to_string(), statistic_source: source.to_string(), pinned_reference: reference.to_string() });
    // Collect the operations that receive signature inputs - Purpose: Know what depends on live requests
    let input_operations: BTreeSet<String> = summary.signatures.iter().flat_map(|signature| signature.inputs.iter().map(|pair| pair.1.clone())).collect();
    // Take the first input name - Purpose: Trace the data the statistic is computed from
    let data_name = operation.inputs.first().cloned().unwrap_or_default();
    // Collect everything the data depends on - Purpose: Learn whether live inputs reach it
    let mut sources = model_summary_ancestors(summary, &data_name);
    // Include the data operation itself - Purpose: It may be the input
    sources.insert(data_name.clone());
    // Check whether any live input is among the sources - Purpose: Tell batch statistics from constants
    let depends_on_input = sources.iter().any(|name| input_operations.contains(name));
    // Check for placeholders that are not signature inputs - Purpose: Fail closed on data of unknown origin
    let has_other_placeholder = sources.iter().any(|name| !input_operations.contains(name) && model_summary_find_operation(summary, name).map(|found| found.op_type == "Placeholder").unwrap_or(false));
    // Match block: classify by the class of the catalog row - Purpose: Apply the rule that fits the operation
    // Select by class - Purpose: Choose the rule
    match *class {
        // Reductions and normalizations - Purpose: Decide by axes and by the data they read
        "reduction" | "normalization" => {
            // Conditional block: data that no live input reaches is a pinned constant, unless its origin is unknown - Purpose: Recognize frozen statistics
            // Check the dependence - Purpose: Detect constant data
            if !depends_on_input {
                // Return pinned_constant or undetermined - Purpose: Never call unknown data pinned
                return if has_other_placeholder { make("undetermined", "") } else { make("pinned_constant", &data_name) };
            }
            // Read the axes, treating the normalization default as including the batch axis - Purpose: Learn what is reduced
            let axes = if *class == "normalization" && !operation.attributes.contains_key("axes") { Some(vec![0]) } else { statistic_operation_catalog_axes(summary, operation) };
            // Match block: decide from the axes - Purpose: Apply the batch axis rule
            // Select by the axes - Purpose: Choose the verdict
            match axes {
                // An empty ONNX list means every axis unless the model asks for no operation - Purpose: Every axis includes the batch
                Some(list) if list.is_empty() && summary.format_name == "onnx" => if operation.attributes.get("noop_with_empty_axes").map(|text| text == "i:1").unwrap_or(false) { None } else { make("batch_computed", &data_name) },
                // Axis zero is the batch axis - Purpose: This is a dynamic batch statistic
                Some(list) if list.contains(&0) => make("batch_computed", &data_name),
                // Only inner axes are reduced - Purpose: A per-request reduction is not a statistic of the batch
                Some(list) if list.iter().all(|axis| *axis > 0) => None,
                // Negative or unreadable axes - Purpose: Fail closed and let strict mode decide
                _ => make("undetermined", ""),
            }
        }
        // Batch normalization - Purpose: Depends on the training mode flag
        "batch_normalization" => {
            // Read the training flag of either framework - Purpose: Batch statistics are used only in training mode
            let training = operation.attributes.get("is_training").map(|text| text == "b:true").unwrap_or(false) || operation.attributes.get("training_mode").map(|text| text == "i:1").unwrap_or(false);
            // Return batch_computed or pinned_constant - Purpose: Apply the flag
            if training && depends_on_input { make("batch_computed", &data_name) } else { make("pinned_constant", &data_name) }
        }
        // Vocabulary lookups - Purpose: Find the file that fills the table
        "lookup" => {
            // Take the table name - Purpose: Find its initializer
            let table = operation.inputs.first().cloned().unwrap_or_default();
            // Find the initializer of the table - Purpose: Learn the asset file
            let initializer = summary.operations.iter().find(|candidate| candidate.op_type.starts_with("InitializeTableFromTextFile") && candidate.inputs.first() == Some(&table));
            // Read the file name constant - Purpose: Name the asset
            let file_name = initializer.and_then(|found| found.inputs.get(1)).and_then(|name| model_summary_find_operation(summary, name)).and_then(|constant| constant.attributes.get("value_strings")).map(|text| text.rsplit('/').next().unwrap_or("").to_string());
            // Match block: decide from what was found - Purpose: Report the asset or the unknown
            // Select by the result - Purpose: Choose the verdict
            match file_name {
                // A file name was found - Purpose: The lookup is pinned by an asset file
                Some(name) if !name.is_empty() => make("asset_file", &name),
                // No readable initializer - Purpose: Fail closed
                _ => make("undetermined", ""),
            }
        }
        // Bucketize cut points are attributes - Purpose: Treat them as pinned constants
        _ => make("pinned_constant", &data_name),
    }
}
// Function statistic_operation_catalog_scan takes a summary and returns every statistic operation, sorted by name - Purpose: List the statistics for inspection and for the gates
// Define a function called statistic_operation_catalog_scan - Purpose: Classify the whole graph
pub fn statistic_operation_catalog_scan(summary: &ModelSummary) -> Vec<StatisticOperation> {
    // Classify every operation and keep the statistics - Purpose: Collect the findings
    let mut found: Vec<StatisticOperation> = summary.operations.iter().filter_map(|operation| statistic_operation_catalog_find_source(summary, operation)).collect();
    // Sort by operation name - Purpose: Keep output deterministic
    found.sort_by(|left, right| left.operation_name.cmp(&right.operation_name));
    // Return the findings - Purpose: Hand them to the caller
    found
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the Chicago style catalog tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import the signature type - Purpose: Mark an input
    use crate::model_summary::SignatureSummary;
    // Import the ordered map - Purpose: Build attributes
    use std::collections::BTreeMap;
    // Define a helper that builds an operation - Purpose: Keep tests short
    fn operation(name: &str, op_type: &str, inputs: &[&str], attributes: &[(&str, &str)]) -> GraphOperation {
        // Return the operation - Purpose: Provide test data
        GraphOperation { name: name.to_string(), op_type: op_type.to_string(), inputs: inputs.iter().map(|input| input.to_string()).collect(), attributes: attributes.iter().map(|(key, value)| (key.to_string(), value.to_string())).collect::<BTreeMap<String, String>>() }
    }
    // Define a helper that builds a summary with one input called x - Purpose: Keep tests short
    fn summary(operations: Vec<GraphOperation>) -> ModelSummary {
        // Return the summary - Purpose: Provide test data
        ModelSummary { format_name: "test".to_string(), operations, signatures: vec![SignatureSummary { name: "s".to_string(), inputs: vec![("x".to_string(), "x".to_string())], outputs: vec![] }], asset_files: vec![], empty_asset_files: vec![], transformed_column_names: vec![], byte_digest: String::new(), graph_digest: String::new(), transform_digest: None, size_in_bytes: 0 }
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called reductions_are_classified_by_axes_and_data - Purpose: Check each source kind
    fn reductions_are_classified_by_axes_and_data() {
        // Build a model with four reductions - Purpose: Provide one example of each outcome
        let model = summary(vec![operation("x", "Placeholder", &[], &[]), operation("zero", "Const", &[], &[("value_integers", "0")]), operation("one", "Const", &[], &[("value_integers", "1")]), operation("computed", "Range", &[], &[]), operation("batch", "Mean", &["x", "zero"], &[]), operation("row", "Mean", &["x", "one"], &[]), operation("unknown", "Mean", &["x", "computed"], &[]), operation("frozen", "Mean", &["zero", "zero"], &[])]);
        // Define a lookup helper - Purpose: Keep assertions short
        let find = |name: &str| statistic_operation_catalog_find_source(&model, model.operations.iter().find(|candidate| candidate.name == name).unwrap());
        // Assert axis zero is a batch statistic - Purpose: Check the main fault
        assert_eq!(find("batch").unwrap().statistic_source, "batch_computed");
        // Assert a per-row reduction is not a statistic - Purpose: Avoid false blockers
        assert!(find("row").is_none());
        // Assert computed axes are undetermined - Purpose: Fail closed
        assert_eq!(find("unknown").unwrap().statistic_source, "undetermined");
        // Assert constant data is pinned - Purpose: Recognize frozen statistics
        assert_eq!(find("frozen").unwrap().statistic_source, "pinned_constant");
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test with a long name - Purpose: Check lookups and batch normalization
    fn lookups_report_their_asset_file_and_training_mode_batch_norm_is_batch_computed() {
        // Build a model with a lookup and a batch normalization - Purpose: Provide both examples
        let model = summary(vec![operation("x", "Placeholder", &[], &[]), operation("table", "HashTableV2", &[], &[]), operation("file", "Const", &[], &[("value_strings", "assets/words.txt")]), operation("init", "InitializeTableFromTextFileV2", &["table", "file"], &[]), operation("find", "LookupTableFindV2", &["table", "x"], &[]), operation("norm", "FusedBatchNormV3", &["x"], &[("is_training", "b:true")])]);
        // Scan the model - Purpose: Run the code under test
        let found = statistic_operation_catalog_scan(&model);
        // Assert the asset file name - Purpose: Check the file lookup
        assert_eq!(found.iter().find(|item| item.operation_name == "find").unwrap().pinned_reference, "words.txt");
        // Assert training mode is a batch statistic - Purpose: Check the flag rule
        assert_eq!(found.iter().find(|item| item.operation_name == "norm").unwrap().statistic_source, "batch_computed");
    }
}

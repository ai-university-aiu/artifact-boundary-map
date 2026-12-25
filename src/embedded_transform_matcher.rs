// Module embedded_transform_matcher: finds the training transform inside an ONNX model whose steps carry no scope name - Purpose: Exporters such as skl2onnx write no scope, and a correct export must not be reported as going around its own transform
// Import the failure type - Purpose: Hashing can exceed a limit
use crate::error_model::Outcome;
// Import the node hashes - Purpose: Two steps are the same when their computation is the same
use crate::graph_digest::{graph_digest_input_labels, graph_digest_node_hashes};
// Import the model summary - Purpose: The graphs to compare
use crate::model_summary::{model_summary_in_scope, ModelSummary};
// Import the limits - Purpose: Bound the hashing
use crate::resource_limits::ResourceLimits;
// Import ordered collections - Purpose: Deterministic matching
use std::collections::{BTreeMap, BTreeSet};

// Function embedded_transform_matcher_mark takes the training summary, a serving summary, the scope name, and limits - Purpose: Put the steps that equal the training transform inside the scope
// Define a function called embedded_transform_matcher_mark - Purpose: Recognise an unscoped transform
pub fn embedded_transform_matcher_mark(training: &ModelSummary, serving: &mut ModelSummary, scope: &str, limits: &ResourceLimits) -> Outcome<()> {
    // Only two ONNX graphs are compared, and only when the serving model names no step in the scope - Purpose: A stated scope is always believed
    if training.format_name != "onnx" || serving.format_name != "onnx" || serving.operations.iter().any(|operation| model_summary_in_scope(&operation.name, scope)) { return Ok(()); }
    // Hash every computing step of the training transform - Purpose: Inputs are identified by their names
    let wanted_by_name = graph_digest_node_hashes(&training.operations, &graph_digest_input_labels(&training.signatures), limits)?;
    // Hash every computing step of the serving model - Purpose: The same way
    let served = graph_digest_node_hashes(&serving.operations, &graph_digest_input_labels(&serving.signatures), limits)?;
    // Collect the two sets of hashes - Purpose: Containment is judged on computations
    let (wanted, found): (BTreeSet<&String>, BTreeSet<&String>) = (wanted_by_name.values().collect(), served.values().collect());
    // Require a step that computes something and every training step present - Purpose: A transform that is only partly there is not there
    if !training.operations.iter().any(|operation| operation.op_type != "Placeholder" && operation.op_type != "Const") || !wanted.is_subset(&found) { return Ok(()); }
    // Give each matched step its scoped name - Purpose: The gates read the scope from the name
    let renamed: BTreeMap<String, String> = served.iter().filter(|(_, hash)| wanted.contains(hash)).map(|(name, _)| (name.clone(), format!("{scope}/{name}"))).collect();
    // Define the renaming of one reference - Purpose: Unmatched names stay
    let rename = |name: &mut String| if let Some(new) = renamed.get(name) { *name = new.clone(); };
    // Loop block: for each operation, rename it and what it reads - Purpose: Keep the edges joined
    for operation in &mut serving.operations {
        // Rename the step - Purpose: Put it in the scope
        rename(&mut operation.name);
        // Rename its inputs - Purpose: Point at the new names
        operation.inputs.iter_mut().for_each(rename);
    }
    // Loop block: for each signature output, rename the producing step - Purpose: Outputs still name a real step
    for signature in &mut serving.signatures { signature.outputs.iter_mut().for_each(|output| rename(&mut output.1)); }
    // Record that serving holds the training transform - Purpose: Version pinning compares equal digests
    serving.transform_digest = training.transform_digest.clone();
    // Report success - Purpose: Done
    Ok(())
}

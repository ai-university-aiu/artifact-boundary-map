// Module raw_bypass_detection: finds raw columns that reach the model without the frozen transform - Purpose: Catch the first training-serving skew cause before release
// Import the analysis type - Purpose: Read the evidence
use crate::analysis_loader::BoundaryAnalysis;
// Import the graph helpers - Purpose: Name edges and pick signatures
use crate::boundary_graph::{boundary_graph_edge_artifact, boundary_graph_edge_client, boundary_graph_edge_signature, boundary_graph_selected_signatures, boundary_graph_serving_model};
// Import the violation record - Purpose: Return findings
use crate::boundary_types::BoundaryViolation;
// Import the graph helpers - Purpose: Trace inputs forward
use crate::model_summary::{model_summary_around_scope, model_summary_in_scope, model_summary_reachable_from};
// Import the violation builder - Purpose: Make records
use crate::violation_builder::violation_builder_new;
// Define the rule name constant - Purpose: Name the gate in every violation it raises
const RULE: &str = "raw_bypass_detection";
// Function raw_bypass_detection_find_raw_bypasses takes an analysis and returns the raw bypass violations - Purpose: Apply the raw bypass gate
// Define a function called raw_bypass_detection_find_raw_bypasses - Purpose: Run the gate
pub fn raw_bypass_detection_find_raw_bypasses(analysis: &BoundaryAnalysis) -> Vec<BoundaryViolation> {
    // Create an empty violation list - Purpose: Collect findings
    let mut violations: Vec<BoundaryViolation> = Vec::new();
    // Take the contract - Purpose: Read the promise
    let contract = &analysis.contract;
    // Take the serving model or explain its absence - Purpose: Fail closed when there is nothing to judge
    let Some(model) = boundary_graph_serving_model(analysis) else {
        // Name an edge to point at - Purpose: Every finding names an edge
        let edge = boundary_graph_edge_artifact(&analysis.artifacts.first().map(|artifact| artifact.identifier.clone()).unwrap_or_else(|| "none".to_string()));
        // Add an undetermined warning - Purpose: Never pass silently
        violations.push(violation_builder_new("raw_bypass", "warning", &edge, RULE, "The runtime manifest attaches no model that this tool can read, so the boundary could not be judged.", "Attach a saved model, an ONNX model, or an artifact declaration in the runtime manifest.", &[("manifest", analysis.runtime.clone())], "undetermined"));
        // Return the findings - Purpose: Stop here
        return violations;
    };
    // Take the model summary - Purpose: Trace its graph
    let summary = model.summary.as_ref().expect("serving model has a summary");
    // Take the judged signatures - Purpose: Judge each one
    let signatures = boundary_graph_selected_signatures(analysis);
    // Conditional block: no signature to judge is itself a finding - Purpose: A model with no signature, or a missing named signature, cannot be called safe
    // Check for an empty list - Purpose: Detect the case
    if signatures.is_empty() {
        // Name the missing signature - Purpose: Point at it
        let name = if contract.model_signature.is_empty() { "none".to_string() } else { contract.model_signature.clone() };
        // Add an undetermined warning - Purpose: Fail closed
        violations.push(violation_builder_new("raw_bypass", "warning", &boundary_graph_edge_signature(&name), RULE, &format!("The model has no signature named {} to judge.", name), "Check model_signature in the contract against the signatures the model offers.", &[("signature", name.clone())], "undetermined"));
        // Return the findings - Purpose: Nothing more to judge
        return violations;
    }
    // Loop block: judge each signature - Purpose: Two signatures in one model are judged separately
    // For each signature - Purpose: Judge it
    for signature in &signatures {
        // Loop block: judge each input - Purpose: Every input that matches a raw column is checked
        // For each input pair - Purpose: Judge it
        for (logical_name, operation_name) in &signature.inputs {
            // Check whether the input is a raw column - Purpose: Only raw columns must pass through the transform
            let is_raw_column = contract.raw_column_names.contains(logical_name);
            // Conditional block: raw bytes serving must route raw columns through the embedded transform - Purpose: Apply the expected stage rule
            // Check the stage and the column - Purpose: Select the case
            if contract.expected_input_stage == "raw_bytes" && is_raw_column {
                // Check whether the input reaches the transform scope - Purpose: Prove the transform sits on the path
                let reaches_transform = model_summary_reachable_from(summary, operation_name).iter().any(|name| model_summary_in_scope(name, &contract.transform_scope_name));
                // Conditional block: no transform on the path is a raw bypass - Purpose: Report the blocker
                // Check the flag - Purpose: Detect the bypass
                if !reaches_transform {
                    // Add a proven blocker - Purpose: Stop the release
                    violations.push(violation_builder_new("raw_bypass", "blocker", &boundary_graph_edge_signature(&signature.name), RULE, &format!("The raw column {} reaches the model without passing through the frozen transform.", logical_name), "Export the model with the transform embedded, or declare a client transform in the contract if preparation happens outside the server.", &[("signature_input", logical_name.clone()), ("operation", operation_name.clone()), ("transform_scope", contract.transform_scope_name.clone())], "proven"));
                // Otherwise look for a second path that goes around the transform - Purpose: One path through the transform does not make the other paths safe
                } else if let Some(path) = model_summary_around_scope(summary, operation_name, &signature.outputs, &contract.transform_scope_name, contract.state_policy != "frozen_only") {
                    // Add a proven blocker - Purpose: Stop the release on a partial bypass
                    violations.push(violation_builder_new("raw_bypass", "blocker", &boundary_graph_edge_signature(&signature.name), RULE, &format!("The raw column {} feeds the frozen transform but also reaches the model along a path that goes around it.", logical_name), "Route every use of the raw column through the frozen transform.", &[("signature_input", logical_name.clone()), ("operation", operation_name.clone()), ("transform_scope", contract.transform_scope_name.clone()), ("path_around_transform", path.join(" > "))], "proven"));
                }
            }
            // Conditional block: pre-transformed serving must not receive raw columns - Purpose: Apply the other expected stage rule
            // Check the stage - Purpose: Select the case
            if contract.expected_input_stage == "pre_transformed_tensors" {
                // Name the client edge - Purpose: Point at the handoff
                let edge = boundary_graph_edge_client(&signature.name);
                // Conditional block: a raw column in the signature means the client sends raw data - Purpose: Report the blocker
                // Check the flag - Purpose: Detect the bypass
                if is_raw_column {
                    // Add a proven blocker - Purpose: Stop the release
                    violations.push(violation_builder_new("raw_bypass", "blocker", &edge, RULE, &format!("The signature expects pre-transformed input, yet it accepts the raw column {}.", logical_name), "Rename the input to its transformed column or move the transform into the model.", &[("signature_input", logical_name.clone())], "proven"));
                // Otherwise check the name is a known transformed column - Purpose: Catch unknown inputs
                } else if !contract.transformed_column_names.contains(logical_name) {
                    // Add an undetermined warning - Purpose: Fail closed
                    violations.push(violation_builder_new("raw_bypass", "warning", &edge, RULE, &format!("The input {} is neither a raw column nor a transformed column of the contract, so it could not be classified.", logical_name), "List the column in raw_column_names or transformed_column_names.", &[("signature_input", logical_name.clone())], "undetermined"));
                }
            }
        }
    }
    // Loop block: a raw column that no judged signature accepts is suspicious - Purpose: Catch a contract that names a column the model does not have
    // For each raw column - Purpose: Check it exists
    for column in &contract.raw_column_names {
        // Conditional block: the column is absent from every judged signature - Purpose: Report the mismatch
        // Search the inputs - Purpose: Detect the absence
        if !signatures.iter().any(|signature| signature.inputs.iter().any(|pair| &pair.0 == column)) {
            // Add an undetermined warning - Purpose: Fail closed
            violations.push(violation_builder_new("raw_bypass", "warning", &boundary_graph_edge_signature(&signatures[0].name), RULE, &format!("The contract names the raw column {} but the signature has no such input.", column), "Check the column name in the contract against the model signature.", &[("raw_column", column.clone())], "undetermined"));
        }
    }
    // Return the findings - Purpose: Hand them to the caller
    violations
}

// Module freeze_verification: finds statistics that are not frozen - Purpose: Catch live batch statistics, missing vocabularies, and raw arithmetic outside the transform
// Import the analysis type - Purpose: Read the evidence
use crate::analysis_loader::BoundaryAnalysis;
// Import the graph helpers - Purpose: Name edges and pick signatures
use crate::boundary_graph::{boundary_graph_edge_artifact, boundary_graph_edge_signature, boundary_graph_selected_signatures, boundary_graph_serving_model};
// Import the violation record - Purpose: Return findings
use crate::boundary_types::BoundaryViolation;
// Import the graph helpers - Purpose: Trace inputs forward
use crate::model_summary::{model_summary_consumers, model_summary_in_scope, model_summary_reachable_from, ModelSummary, MODEL_SUMMARY_SHAPE_ONLY};
// Import the catalog scan - Purpose: Classify statistics
use crate::statistic_operation_catalog::statistic_operation_catalog_scan;
// Import the violation builder - Purpose: Make records
use crate::violation_builder::violation_builder_new;
// Import the ordered set - Purpose: Hold reachable names
use std::collections::BTreeSet;
// Define the rule name constant - Purpose: Name the gate in every violation it raises
const RULE: &str = "freeze_verification";
// Function freeze_verification_vocabulary_available takes an analysis, a model summary, and a file name and says whether the vocabulary shipped with content - Purpose: Check the asset among the model's assets and the attached artifacts
// Define a function called freeze_verification_vocabulary_available - Purpose: Decide availability
fn freeze_verification_vocabulary_available(analysis: &BoundaryAnalysis, summary: &ModelSummary, name: &str) -> bool {
    // Check the model's own assets folder for a non-empty file - Purpose: SavedModel exports ship vocabularies in assets
    let shipped_with_model = summary.asset_files.iter().any(|asset| asset == name) && !summary.empty_asset_files.iter().any(|asset| asset == name);
    // Check the attached vocabulary artifacts - Purpose: Manifests may attach vocabularies separately
    let attached = analysis.artifacts.iter().any(|artifact| artifact.kind == "vocabulary_asset" && artifact.present && artifact.record.size_in_bytes > 0 && artifact.written_location.rsplit('/').next() == Some(name));
    // Return whether either holds - Purpose: Either place counts
    shipped_with_model || attached
}
// Function freeze_verification_find_unfrozen_statistics takes an analysis and returns the freeze violations - Purpose: Apply the freeze gate
// Define a function called freeze_verification_find_unfrozen_statistics - Purpose: Run the gate
pub fn freeze_verification_find_unfrozen_statistics(analysis: &BoundaryAnalysis) -> Vec<BoundaryViolation> {
    // Create an empty violation list - Purpose: Collect findings
    let mut violations: Vec<BoundaryViolation> = Vec::new();
    // Take the serving model or stop - Purpose: The raw bypass gate already reports its absence
    let Some(model) = boundary_graph_serving_model(analysis) else { return violations };
    // Take the model summary - Purpose: Trace its graph
    let summary = model.summary.as_ref().expect("serving model has a summary");
    // Name the model's artifact edge - Purpose: Point missing vocabulary findings at it
    let model_edge = boundary_graph_edge_artifact(&model.identifier);
    // Take the judged signatures - Purpose: Know the serving path
    let signatures = boundary_graph_selected_signatures(analysis);
    // Collect what each signature's inputs reach - Purpose: Limit findings to the serving path
    let reach: Vec<(String, BTreeSet<String>)> = signatures.iter().map(|signature| (signature.name.clone(), signature.inputs.iter().flat_map(|pair| { let mut set = model_summary_reachable_from(summary, &pair.1); set.insert(pair.1.clone()); set }).collect())).collect();
    // Loop block: judge each statistic operation that lies on a serving path - Purpose: Apply the batch and vocabulary rules
    // For each statistic operation - Purpose: Judge it
    for statistic in statistic_operation_catalog_scan(summary) {
        // Find the signature whose path holds the operation, or skip it - Purpose: Ignore operations off the serving path
        let Some((signature_name, _)) = reach.iter().find(|(_, set)| set.contains(&statistic.operation_name)) else { continue };
        // Name the signature edge - Purpose: Point at it
        let edge = boundary_graph_edge_signature(signature_name);
        // Build the evidence - Purpose: Show what was found
        let evidence = [("operation", statistic.operation_name.clone()), ("statistic_kind", statistic.statistic_kind.clone()), ("statistic_source", statistic.statistic_source.clone())];
        // Match block: act on the source of the statistic - Purpose: Apply one rule per source
        // Select by source - Purpose: Choose the rule
        match statistic.statistic_source.as_str() {
            // Add a proven blocker - Purpose: Stop the release
            "batch_computed" => violations.push(violation_builder_new("dynamic_batch_statistic", "blocker", &edge, RULE, &format!("The operation {} computes a {} from the live batch of requests, so one answer depends on who else is asking.", statistic.operation_name, statistic.statistic_kind), "Compute the statistic during training and store it as a constant inside the frozen transform.", &evidence, "proven")),
            // Add an undetermined warning - Purpose: Fail closed
            "undetermined" => violations.push(violation_builder_new("dynamic_batch_statistic", "warning", &edge, RULE, &format!("The operation {} uses a statistic whose source could not be determined from the files.", statistic.operation_name), "Make the statistic a constant, or run in strict mode to treat this as a blocker.", &evidence, "undetermined")),
            // A vocabulary lookup - Purpose: Check the file shipped
            "asset_file"
                // Conditional block: the file is absent or empty - Purpose: Report the missing vocabulary
                // Test availability - Purpose: Detect the fault
                if !freeze_verification_vocabulary_available(analysis, summary, &statistic.pinned_reference) => {
                    // Add a proven blocker - Purpose: Stop the release
                    violations.push(violation_builder_new("missing_vocabulary_asset", "blocker", &model_edge, RULE, &format!("The lookup {} needs the vocabulary file {}, which is missing or empty.", statistic.operation_name, statistic.pinned_reference), "Ship the vocabulary file inside the model assets folder or attach it in the runtime manifest.", &evidence, "proven"));
                }
            // Pinned constants are fine - Purpose: Nothing to report
            _ => {}
        }
    }
    // Add the state policy findings - Purpose: Apply frozen_only
    violations.extend(freeze_verification_state_policy(analysis, summary, &signatures));
    // Loop block: every extra vocabulary the contract requires must be present - Purpose: Check contract demands directly
    // For each required name - Purpose: Check it
    for name in &analysis.contract.extra_vocabulary_assets {
        // Conditional block: the vocabulary is absent - Purpose: Report it
        // Test availability - Purpose: Detect the fault
        if !freeze_verification_vocabulary_available(analysis, summary, name) {
            // Add a proven blocker - Purpose: Stop the release
            violations.push(violation_builder_new("missing_vocabulary_asset", "blocker", &model_edge, RULE, &format!("The contract requires the vocabulary file {}, which is missing or empty.", name), "Ship the vocabulary file or remove it from extra_vocabulary_assets.", &[("vocabulary_file", name.clone())], "proven"));
        }
    }
    // Return the findings - Purpose: Hand them to the caller
    violations
}
// Function freeze_verification_state_policy takes an analysis, a summary, and signatures and returns frozen_only violations - Purpose: Report operations outside the transform that compute directly on inputs
// Define a function called freeze_verification_state_policy - Purpose: Apply the state policy
fn freeze_verification_state_policy(analysis: &BoundaryAnalysis, summary: &ModelSummary, signatures: &[crate::model_summary::SignatureSummary]) -> Vec<BoundaryViolation> {
    // Create an empty list - Purpose: Collect findings
    let mut violations: Vec<BoundaryViolation> = Vec::new();
    // Conditional block: only frozen_only forbids extra computation - Purpose: allow_stateless_operations permits it
    // Check the policy and stage - Purpose: Skip other policies
    if analysis.contract.state_policy != "frozen_only" || analysis.contract.expected_input_stage != "raw_bytes" {
        // Return nothing - Purpose: Nothing to judge
        return violations;
    }
    // Build the forward edges - Purpose: Find direct readers of inputs
    let consumers = model_summary_consumers(summary);
    // Loop block: for each input that does reach the transform, look at its direct readers - Purpose: Inputs that never reach it are already raw bypasses
    // For each signature - Purpose: Judge it
    for signature in signatures {
        // For each input - Purpose: Judge it
        for (logical_name, operation_name) in &signature.inputs {
            // Check the input reaches the transform - Purpose: Skip raw bypasses already reported
            let reaches = model_summary_reachable_from(summary, operation_name).iter().any(|name| model_summary_in_scope(name, &analysis.contract.transform_scope_name));
            // Loop block: for each direct reader outside the transform that computes, report it - Purpose: Report arithmetic on raw inputs
            // For each direct reader of a raw input that reaches the transform - Purpose: Examine it
            for reader in consumers.get(operation_name).cloned().unwrap_or_default().iter().filter(|_| reaches && analysis.contract.raw_column_names.contains(logical_name)) {
                // Take the reader's operation type - Purpose: Skip structural operations
                let op_type = summary.operations.iter().find(|operation| &operation.name == reader).map(|operation| operation.op_type.clone()).unwrap_or_default();
                // Conditional block: a computing operation outside the transform is a violation - Purpose: Apply the frozen_only rule
                // Check the scope and type - Purpose: Detect computation outside the transform
                if !model_summary_in_scope(reader, &analysis.contract.transform_scope_name) && !["Identity", "IdentityN", "NoOp", "StopGradient", "PlaceholderWithDefault"].contains(&op_type.as_str()) && !MODEL_SUMMARY_SHAPE_ONLY.contains(&op_type.as_str()) {
                    // Add a proven blocker - Purpose: Stop the release
                    violations.push(violation_builder_new("raw_bypass", "blocker", &boundary_graph_edge_signature(&signature.name), "freeze_verification", &format!("The operation {} computes on the raw column {} outside the frozen transform, which the frozen_only policy forbids.", reader, logical_name), "Move the operation into the frozen transform, or change state_policy to allow_stateless_operations if it holds no statistic.", &[("operation", reader.clone()), ("operation_type", op_type), ("signature_input", logical_name.clone())], "proven"));
                }
            }
        }
    }
    // Return the findings - Purpose: Hand them to the caller
    violations
}

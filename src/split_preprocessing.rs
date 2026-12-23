// Module split_preprocessing: checks transforms that run outside the server - Purpose: Pin phone, browser, and gateway steps against the training parameters
// Import the analysis type - Purpose: Read the contract
use crate::analysis_loader::BoundaryAnalysis;
// Import the edge naming helper - Purpose: Point at the client edge
use crate::boundary_graph::boundary_graph_edge_client;
// Import the violation record - Purpose: Return findings
use crate::boundary_types::BoundaryViolation;
// Import the digest helpers - Purpose: Digest parameters in canonical form
use crate::content_digest::{content_digest_canonical_json, content_digest_of_text};
// Import the violation builder - Purpose: Make records
use crate::violation_builder::violation_builder_new;
// Define the rule name constant - Purpose: Name the check in every violation it raises
const RULE: &str = "split_preprocessing";
// Function split_preprocessing_parameter_digest takes parameters and returns their canonical digest - Purpose: Give equal settings in any order the same digest
// Define a function called split_preprocessing_parameter_digest - Purpose: Digest declared settings
pub fn split_preprocessing_parameter_digest(parameters: &std::collections::BTreeMap<String, serde_json::Value>) -> String {
    // Return the digest of the sorted compact JSON - Purpose: Ignore the order in which settings were written
    content_digest_of_text(&content_digest_canonical_json(&serde_json::to_value(parameters).unwrap_or_default()))
}
// Function split_preprocessing_check_declarations takes an analysis and returns the declaration violations - Purpose: Apply the declaration check
// Define a function called split_preprocessing_check_declarations - Purpose: Run the check
pub fn split_preprocessing_check_declarations(analysis: &BoundaryAnalysis) -> Vec<BoundaryViolation> {
    // Create an empty violation list - Purpose: Collect findings
    let mut violations: Vec<BoundaryViolation> = Vec::new();
    // Loop block: judge each declared client transform - Purpose: Check completeness and equality
    // For each declaration - Purpose: Judge it
    for declaration in &analysis.contract.client_transforms {
        // Name the client edge - Purpose: Point at it
        let edge = boundary_graph_edge_client(&declaration.declaration_identifier);
        // Take the identifier - Purpose: Use it in evidence
        let identifier = declaration.declaration_identifier.clone();
        // Conditional block: missing digests or columns make the declaration incomplete - Purpose: Fail closed on half-written declarations
        // Check the required parts - Purpose: Detect incompleteness
        if declaration.parameter_digest.is_empty() || declaration.training_reference_parameter_digest.is_empty() || declaration.covered_column_names.is_empty() || declaration.operation_name.is_empty() {
            // Add an undetermined warning - Purpose: Never pass silently
            violations.push(violation_builder_new("version_mismatch", "warning", &edge, RULE, &format!("The client transform declaration {} is incomplete, so it could not be compared with training.", identifier), "Fill in the operation name, the covered columns, and both parameter digests.", &[("declaration", identifier.clone())], "undetermined"));
            // Skip the equality checks - Purpose: They need complete digests
            continue;
        }
        // Compute the digest of the declared parameters - Purpose: Check the declaration agrees with itself
        let computed = split_preprocessing_parameter_digest(&declaration.parameters);
        // Conditional block: declared parameters that do not match their own digest are inconsistent - Purpose: Catch stale digests
        // Compare the digests - Purpose: Detect the inconsistency
        if computed != declaration.parameter_digest {
            // Add a proven blocker - Purpose: Stop the release
            violations.push(violation_builder_new("version_mismatch", "blocker", &edge, RULE, &format!("The parameters declared for {} do not match the digest declared with them.", identifier), "Recompute parameter_digest from the declared parameters.", &[("declaration", identifier.clone()), ("computed_digest", computed.clone()), ("declared_digest", declaration.parameter_digest.clone())], "proven"));
        }
        // Conditional block: declared parameters that differ from training are a mismatch - Purpose: Pin the client step to training
        // Compare the digests - Purpose: Detect the mismatch
        if declaration.parameter_digest != declaration.training_reference_parameter_digest {
            // Add an inferred blocker - Purpose: The tool cannot see client code, so this is declared and compared, never proven
            violations.push(violation_builder_new("version_mismatch", "blocker", &edge, RULE, &format!("The client transform {} uses different parameters from the ones used in training.", identifier), "Make the client use the training parameters such as the same interpolation mode and antialias setting.", &[("declaration", identifier.clone()), ("declared_digest", declaration.parameter_digest.clone()), ("training_digest", declaration.training_reference_parameter_digest.clone())], "inferred"));
        }
        // Conditional block: an image resize must say how it interpolates and whether it smooths - Purpose: These two settings are the usual cause of silent skew
        // Check for the two settings - Purpose: Detect the gap
        if declaration.operation_name == "resize_image" && (!declaration.parameters.contains_key("interpolation_mode") || !declaration.parameters.contains_key("antialias_enabled")) {
            // Add an undetermined warning - Purpose: Fail closed
            violations.push(violation_builder_new("version_mismatch", "warning", &edge, RULE, &format!("The image resize declared as {} does not state its interpolation mode and antialias setting.", identifier), "Declare interpolation_mode and antialias_enabled so they can be pinned against training.", &[("declaration", identifier.clone())], "undetermined"));
        }
    }
    // Return the findings - Purpose: Hand them to the caller
    violations
}

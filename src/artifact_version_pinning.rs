// Module artifact_version_pinning: compares the transform that serving loads with the one training made - Purpose: Catch two transforms that carry the same name but differ in content
// Import the analysis type - Purpose: Read the evidence
use crate::analysis_loader::BoundaryAnalysis;
// Import the edge naming helpers - Purpose: Point at edges
use crate::boundary_graph::{boundary_graph_edge_artifact, boundary_graph_edge_training};
// Import the violation record - Purpose: Return findings
use crate::boundary_types::BoundaryViolation;
// Import the violation builder - Purpose: Make records
use crate::violation_builder::violation_builder_new;
// Define the rule name constant - Purpose: Name the gate in every violation it raises
const RULE: &str = "artifact_version_pinning";
// Function artifact_version_pinning_compare_digests takes an analysis and returns the version mismatch violations - Purpose: Apply the version pinning gate
// Define a function called artifact_version_pinning_compare_digests - Purpose: Run the gate
pub fn artifact_version_pinning_compare_digests(analysis: &BoundaryAnalysis) -> Vec<BoundaryViolation> {
    // Create an empty violation list - Purpose: Collect findings
    let mut violations: Vec<BoundaryViolation> = Vec::new();
    // Collect the graph artifacts that serving loads - Purpose: Only they can carry a transform
    let carriers: Vec<&crate::analysis_loader::LoadedArtifact> = analysis.artifacts.iter().filter(|artifact| artifact.summary.is_some()).collect();
    // Name the first training edge - Purpose: Point contract level findings at an edge
    let first_edge = boundary_graph_edge_training(&carriers.first().map(|artifact| artifact.identifier.clone()).unwrap_or_else(|| "none".to_string()));
    // Take the transform digest computed from the training artifact - Purpose: Detect a stale contract
    let training_found = analysis.training.summary.as_ref().and_then(|summary| summary.transform_digest.clone());
    // Conditional block: a pinned digest that differs from the artifact at its location means the contract is stale - Purpose: Judge the artifact, not the claim
    // Check that both digests exist - Purpose: Compare only when both are known
    if let (false, Some(found)) = (analysis.contract.required_artifact_digest.is_empty(), training_found.as_ref()) {
        // Conditional block: the digests differ - Purpose: Report the stale contract
        // Compare the digests - Purpose: Detect staleness
        if *found != analysis.contract.required_artifact_digest {
            // Add a proven blocker - Purpose: Stop the release
            violations.push(violation_builder_new("version_mismatch", "blocker", &first_edge, RULE, "The digest pinned in the contract differs from the transform found at the required artifact location, so the contract is stale.", "Update required_artifact_digest, or restore the transform that the contract describes.", &[("contract_digest", analysis.contract.required_artifact_digest.clone()), ("artifact_digest", found.clone())], "proven"));
        }
    }
    // Conditional block: with no training digest nothing can be compared - Purpose: Fail closed
    // Check for an empty digest - Purpose: Detect the gap
    if analysis.training_digest.is_empty() {
        // Add an undetermined warning - Purpose: Never pass silently
        violations.push(violation_builder_new("version_mismatch", "warning", &first_edge, RULE, "The training transform holds no operations and no digest is pinned, so the serving transform cannot be compared with it.", "Pin required_artifact_digest in the contract or point required_artifact_location at a real transform export.", &[("training_location", analysis.training.written_location.clone())], "undetermined"));
    }
    // Loop block: judge each artifact that serving loads - Purpose: Compare transforms and byte digests
    // For each artifact - Purpose: Judge it
    for artifact in &analysis.artifacts {
        // Take the transform digest of the artifact - Purpose: Compare it with training
        let served = artifact.summary.as_ref().and_then(|summary| summary.transform_digest.clone());
        // Conditional block: a transform that differs from training is a version mismatch - Purpose: Apply the main rule
        // Check both digests exist - Purpose: Compare only when both are known
        if let (false, Some(digest)) = (analysis.training_digest.is_empty(), served.as_ref()) {
            // Conditional block: the digests differ - Purpose: Report the mismatch
            // Compare the digests - Purpose: Detect the mismatch
            if *digest != analysis.training_digest {
                // Add a proven blocker - Purpose: Stop the release
                violations.push(violation_builder_new("version_mismatch", "blocker", &boundary_graph_edge_training(&artifact.identifier), RULE, &format!("The transform loaded by serving from {} is not the transform that training produced, because their graph digests differ.", artifact.identifier), "Export the transform again from the training run named in the contract, and deploy that export.", &[("training_digest", analysis.training_digest.clone()), ("serving_digest", digest.clone()), ("artifact", artifact.identifier.clone())], "proven"));
            }
        }
        // Conditional block: a manifest digest that differs from the bytes at the location is a mismatch - Purpose: Judge the artifact, not the claim
        // Compare the promised and actual digests - Purpose: Detect the mismatch
        if !artifact.expected_digest.is_empty() && artifact.expected_digest != artifact.record.byte_digest {
            // Add a proven blocker - Purpose: Stop the release
            violations.push(violation_builder_new("version_mismatch", "blocker", &boundary_graph_edge_artifact(&artifact.identifier), RULE, &format!("The manifest promises a different digest for {} than the files at its location have.", artifact.identifier), "Redeploy the artifact that the manifest describes, or update the digest in the manifest.", &[("expected_digest", artifact.expected_digest.clone()), ("actual_digest", artifact.record.byte_digest.clone()), ("artifact", artifact.identifier.clone())], "proven"));
        }
    }
    // Return the findings - Purpose: Hand them to the caller
    violations
}

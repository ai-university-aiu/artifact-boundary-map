// Module boundary_types: the data model records of the Specification - Purpose: Hold every document type in one place so that all modules share one definition
// Import the serde traits - Purpose: Write and read these records as JSON
use serde::{Deserialize, Serialize};
// Import the JSON value type - Purpose: Hold free-form client transform parameters
use serde_json::Value;
// Import the ordered map - Purpose: Keep parameter keys sorted
use std::collections::BTreeMap;
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called ArtifactRecord - Purpose: One saved file or folder on the boundary
pub struct ArtifactRecord {
    // Field artifact_identifier - Purpose: Name the artifact
    pub artifact_identifier: String,
    // Field artifact_kind - Purpose: Say what kind of artifact it is
    pub artifact_kind: String,
    // Field location - Purpose: Say where it is kept exactly as written in the contract or manifest
    pub location: String,
    // Field size_in_bytes - Purpose: Report its size
    pub size_in_bytes: u64,
    // Field byte_digest - Purpose: Fingerprint its exact bytes
    pub byte_digest: String,
    // Field graph_digest - Purpose: Fingerprint its canonical graph, or empty when it holds no graph
    pub graph_digest: String,
    // Field digest_algorithm - Purpose: Name the digest method, always sha256
    pub digest_algorithm: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called StatisticOperation - Purpose: One graph operation that depends on a statistic
pub struct StatisticOperation {
    // Field operation_name - Purpose: Name the operation
    pub operation_name: String,
    // Field statistic_kind - Purpose: Say which statistic it uses
    pub statistic_kind: String,
    // Field statistic_source - Purpose: Say where the statistic comes from
    pub statistic_source: String,
    // Field pinned_reference - Purpose: Name the constant or asset that pins it, or empty
    pub pinned_reference: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called BoundaryNode - Purpose: One thing on the boundary
pub struct BoundaryNode {
    // Field node_identifier - Purpose: Name the node
    pub node_identifier: String,
    // Field node_kind - Purpose: Say what kind of node it is
    pub node_kind: String,
    // Field display_name - Purpose: Give a readable label
    pub display_name: String,
    // Field runtime - Purpose: Name the serving runtime for runtime nodes, otherwise empty
    pub runtime: String,
    // Field attached_artifacts - Purpose: List the artifacts attached to the node
    pub attached_artifacts: Vec<ArtifactRecord>,
    // Field detected_statistic_operations - Purpose: List statistic operations found on the node
    pub detected_statistic_operations: Vec<StatisticOperation>,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called BoundaryEdge - Purpose: One handoff between two nodes
pub struct BoundaryEdge {
    // Field edge_identifier - Purpose: Name the edge
    pub edge_identifier: String,
    // Field source_node_identifier - Purpose: Name where the handoff starts
    pub source_node_identifier: String,
    // Field target_node_identifier - Purpose: Name where the handoff ends
    pub target_node_identifier: String,
    // Field edge_kind - Purpose: Say which handoff it is
    pub edge_kind: String,
    // Field edge_verdict - Purpose: Say whether the edge is clean, violated, waived, or undetermined
    pub edge_verdict: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called SignatureDescription - Purpose: The named inputs and outputs of one signature
pub struct SignatureDescription {
    // Field signature_name - Purpose: Name the signature
    pub signature_name: String,
    // Field input_names - Purpose: List its input names
    pub input_names: Vec<String>,
    // Field output_names - Purpose: List its output names
    pub output_names: Vec<String>,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called TransformSummary - Purpose: What was found of the frozen transform in one artifact
pub struct TransformSummary {
    // Field artifact_identifier - Purpose: Name the artifact
    pub artifact_identifier: String,
    // Field transform_digest - Purpose: Fingerprint the transform graph, or empty when none was found
    pub transform_digest: String,
    // Field operation_count - Purpose: Count the operations in the transform
    pub operation_count: u64,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called BoundaryGraph - Purpose: The nodes, edges, and signatures of a boundary
pub struct BoundaryGraph {
    // Field nodes - Purpose: List the nodes
    pub nodes: Vec<BoundaryNode>,
    // Field edges - Purpose: List the edges
    pub edges: Vec<BoundaryEdge>,
    // Field signatures - Purpose: List the signatures
    pub signatures: Vec<SignatureDescription>,
    // Field transform_summaries - Purpose: Summarize the transforms found
    pub transform_summaries: Vec<TransformSummary>,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called EvidenceItem - Purpose: One kind and detail pair of evidence
pub struct EvidenceItem {
    // Field kind - Purpose: Say what kind of evidence this is
    pub kind: String,
    // Field detail - Purpose: Give the detail
    pub detail: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called BoundaryViolation - Purpose: One fault found at the boundary
pub struct BoundaryViolation {
    // Field violation_identifier - Purpose: Give the fault a stable name made from its type, edge, and evidence
    pub violation_identifier: String,
    // Field violation_type - Purpose: Say which kind of fault it is
    pub violation_type: String,
    // Field severity - Purpose: Say whether it is a blocker or a warning
    pub severity: String,
    // Field edge_reference - Purpose: Name the faulty edge
    pub edge_reference: String,
    // Field rule_name - Purpose: Name the gate that found it
    pub rule_name: String,
    // Field message - Purpose: Explain the fault in a plain sentence
    pub message: String,
    // Field remediation_hint - Purpose: Say how to fix it
    pub remediation_hint: String,
    // Field evidence - Purpose: List the evidence
    pub evidence: Vec<EvidenceItem>,
    // Field evidence_confidence - Purpose: Say whether the fault is proven, inferred, or undetermined
    pub evidence_confidence: String,
    // Field waiver_reference - Purpose: Name the covering waiver, or empty
    pub waiver_reference: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called WaiverFinding - Purpose: A problem found with one waiver
pub struct WaiverFinding {
    // Field finding_name - Purpose: Name the problem such as waiver_expired
    pub finding_name: String,
    // Field waiver_identifier - Purpose: Name the waiver
    pub waiver_identifier: String,
    // Field message - Purpose: Explain the problem in a plain sentence
    pub message: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called ReportSummary - Purpose: The counts of a report
pub struct ReportSummary {
    // Field blocker_count - Purpose: Count unwaived blockers
    pub blocker_count: u64,
    // Field warning_count - Purpose: Count unwaived warnings
    pub warning_count: u64,
    // Field waived_count - Purpose: Count waived violations
    pub waived_count: u64,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called BoundaryReport - Purpose: The result of verify_boundary
pub struct BoundaryReport {
    // Field schema_version - Purpose: Name the schema version
    pub schema_version: String,
    // Field tool_version - Purpose: Name the tool version
    pub tool_version: String,
    // Field report_identifier - Purpose: Fingerprint the report body
    pub report_identifier: String,
    // Field contract_identifier - Purpose: Name the contract judged
    pub contract_identifier: String,
    // Field generated_at - Purpose: Say when the report was made
    pub generated_at: String,
    // Field verdict - Purpose: Say pass or fail
    pub verdict: String,
    // Field strict_mode - Purpose: Say whether strict mode was on
    pub strict_mode: bool,
    // Field input_artifacts - Purpose: List every artifact read
    pub input_artifacts: Vec<ArtifactRecord>,
    // Field graph - Purpose: Carry the boundary graph
    pub graph: BoundaryGraph,
    // Field violations - Purpose: List unwaived violations
    pub violations: Vec<BoundaryViolation>,
    // Field waived_violations - Purpose: List waived violations
    pub waived_violations: Vec<BoundaryViolation>,
    // Field waiver_findings - Purpose: List waiver problems
    pub waiver_findings: Vec<WaiverFinding>,
    // Field summary - Purpose: Carry the counts
    pub summary: ReportSummary,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called AdmissionVerdict - Purpose: A short decision for deployment systems
pub struct AdmissionVerdict {
    // Field allowed - Purpose: Say whether the release may go ahead
    pub allowed: bool,
    // Field reason - Purpose: Explain the decision
    pub reason: String,
    // Field blocker_count - Purpose: Count unwaived blockers
    pub blocker_count: u64,
    // Field warning_count - Purpose: Count unwaived warnings
    pub warning_count: u64,
    // Field contract_identifier - Purpose: Name the contract judged
    pub contract_identifier: String,
    // Field report_digest - Purpose: Fingerprint the report body
    pub report_digest: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called ClientTransformDeclaration - Purpose: A transform that runs outside the server
pub struct ClientTransformDeclaration {
    // Field declaration_identifier - Purpose: Name the declaration
    pub declaration_identifier: String,
    // Field execution_site - Purpose: Say where it runs
    pub execution_site: String,
    // Field operation_name - Purpose: Name the operation such as resize_image
    pub operation_name: String,
    // Field covered_column_names - Purpose: List the columns it covers
    pub covered_column_names: Vec<String>,
    // Field parameters - Purpose: Hold its exact settings
    pub parameters: BTreeMap<String, Value>,
    // Field parameter_digest - Purpose: Fingerprint the declared settings
    pub parameter_digest: String,
    // Field training_reference_parameter_digest - Purpose: Fingerprint the settings used in training
    pub training_reference_parameter_digest: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the record be written to reports and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called Waiver - Purpose: A written temporary exception
pub struct Waiver {
    // Field waiver_identifier - Purpose: Name the waiver
    pub waiver_identifier: String,
    // Field violation_type - Purpose: Say which fault type it covers
    pub violation_type: String,
    // Field edge_reference - Purpose: Say which edge it covers
    pub edge_reference: String,
    // Allow the field to be absent when reading - Purpose: Let incomplete entries be reported instead of rejected
    #[serde(default)]
    // Field owner - Purpose: Name the person answerable for it
    pub owner: String,
    // Allow the field to be absent when reading - Purpose: Let incomplete entries be reported instead of rejected
    #[serde(default)]
    // Field created_at - Purpose: Say when it was written
    pub created_at: String,
    // Allow the field to be absent when reading - Purpose: Let incomplete entries be reported instead of rejected
    #[serde(default)]
    // Field expires_at - Purpose: Say when it ends
    pub expires_at: String,
    // Allow the field to be absent when reading - Purpose: Let incomplete entries be reported instead of rejected
    #[serde(default)]
    // Field reason - Purpose: Say why it exists
    pub reason: String,
}
// Derive printing, cloning, JSON conversion, and equality - Purpose: Let the contract be read, written as a draft, and compared in tests
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
// Define a structure called BoundaryContract - Purpose: The promise a team makes about its boundary
pub struct BoundaryContract {
    // Field contract_identifier - Purpose: Name the contract
    pub contract_identifier: String,
    // Allow the field to be absent - Purpose: The signature name is optional
    #[serde(default)]
    // Field model_signature - Purpose: Name the signature to judge, or empty for every signature
    pub model_signature: String,
    // Field expected_input_stage - Purpose: Say whether serving receives raw bytes or pre-transformed tensors
    pub expected_input_stage: String,
    // Field state_policy - Purpose: Say whether only frozen operations or also stateless ones are allowed
    pub state_policy: String,
    // Field required_artifact_location - Purpose: Say where the training transform function is kept
    pub required_artifact_location: String,
    // Allow the field to be absent - Purpose: The digest is optional
    #[serde(default)]
    // Field required_artifact_digest - Purpose: Pin the training transform digest, or empty to compute it
    pub required_artifact_digest: String,
    // Field raw_column_names - Purpose: List the original input columns
    pub raw_column_names: Vec<String>,
    // Field transformed_column_names - Purpose: List the columns after the transform
    pub transformed_column_names: Vec<String>,
    // Allow the field to be absent - Purpose: Client transforms are optional
    #[serde(default)]
    // Field client_transforms - Purpose: Declare transforms that run outside the server
    pub client_transforms: Vec<ClientTransformDeclaration>,
    // Allow the field to be absent - Purpose: Waivers are optional
    #[serde(default)]
    // Field waivers - Purpose: List written exceptions
    pub waivers: Vec<Waiver>,
    // Allow the field to be absent - Purpose: Extra vocabularies are optional
    #[serde(default)]
    // Field extra_vocabulary_assets - Purpose: Name vocabulary files that must be present
    pub extra_vocabulary_assets: Vec<String>,
    // Use a default scope name when absent - Purpose: Follow the TensorFlow Transform convention
    #[serde(default = "boundary_types_default_scope_name")]
    // Field transform_scope_name - Purpose: Name the scope that holds the embedded transform in a serving graph
    pub transform_scope_name: String,
    // Allow the field to be absent - Purpose: Only drafts carry the flag
    #[serde(default)]
    // Field draft - Purpose: Mark a scaffolded contract that a human must review
    pub draft: bool,
}
// Function boundary_types_default_scope_name returns the default transform scope name - Purpose: Supply the serde default for transform_scope_name
// Define a function called boundary_types_default_scope_name - Purpose: Provide the default
fn boundary_types_default_scope_name() -> String {
    // Return the conventional scope name - Purpose: Match TensorFlow Transform exports
    "transform_features_layer".to_string()
}

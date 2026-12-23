// Module violation_builder: makes violation records in one way - Purpose: Give every violation a stable identifier built from its type, edge, and evidence
// Import the violation records - Purpose: Build them
use crate::boundary_types::{BoundaryViolation, EvidenceItem};
// Import the text digest - Purpose: Make the stable identifier
use crate::content_digest::content_digest_of_text;
// Function violation_builder_new takes the parts of a violation and returns the finished record - Purpose: Fill every field and compute the identifier from type, edge, and evidence
// Allow the long parameter list - Purpose: Every field of a violation is a separate fact that the caller states, and bundling them would only move the same eight values into a struct
#[allow(clippy::too_many_arguments)]
// Define a function called violation_builder_new - Purpose: Build one violation, with the long parameter list allowed above
pub fn violation_builder_new(violation_type: &str, severity: &str, edge_reference: &str, rule_name: &str, message: &str, remediation_hint: &str, evidence: &[(&str, String)], evidence_confidence: &str) -> BoundaryViolation {
    // Convert the evidence pairs - Purpose: Store them as records
    let evidence_items: Vec<EvidenceItem> = evidence.iter().map(|(kind, detail)| EvidenceItem { kind: kind.to_string(), detail: detail.clone() }).collect();
    // Build the text that the identifier is made from - Purpose: Tie the identifier to type, edge, and evidence
    let basis = format!("{}|{}|{}", violation_type, edge_reference, evidence.iter().map(|(kind, detail)| format!("{}={}", kind, detail)).collect::<Vec<String>>().join(";"));
    // Return the record with no waiver - Purpose: Waivers are applied later
    BoundaryViolation { violation_identifier: content_digest_of_text(&basis), violation_type: violation_type.to_string(), severity: severity.to_string(), edge_reference: edge_reference.to_string(), rule_name: rule_name.to_string(), message: message.to_string(), remediation_hint: remediation_hint.to_string(), evidence: evidence_items, evidence_confidence: evidence_confidence.to_string(), waiver_reference: String::new() }
}

// Module sarif_writer: writes a report in the Static Analysis Results Interchange Format - Purpose: Show findings where code reviewers already work
// Import the tool version - Purpose: Name the tool version in the log
use crate::boundary_report::TOOL_VERSION;
// Import the report records - Purpose: Read violations
use crate::boundary_types::{BoundaryReport, BoundaryViolation};
// Import the JSON helpers - Purpose: Build the document
use serde_json::{json, Value};
// Function sarif_writer_result takes a violation and whether it is waived and returns one SARIF result - Purpose: Map one violation to one result
// Define a function called sarif_writer_result - Purpose: Build one result
fn sarif_writer_result(violation: &BoundaryViolation, waived: bool) -> Value {
    // Map the severity to a SARIF level - Purpose: Follow the Specification mapping
    let level = if violation.severity == "blocker" { "error" } else { "warning" };
    // Build the result with the edge kept as a property - Purpose: Follow the Specification
    let mut result = json!({"ruleId": violation.violation_type, "level": level, "message": {"text": violation.message}, "logicalLocations": [{"name": violation.edge_reference, "kind": "edge"}], "properties": {"edge_reference": violation.edge_reference, "remediation_hint": violation.remediation_hint, "evidence_confidence": violation.evidence_confidence, "violation_identifier": violation.violation_identifier, "rule_name": violation.rule_name, "waiver_reference": violation.waiver_reference}});
    // Conditional block: waived violations are marked as suppressed - Purpose: Keep them visible yet quiet
    // Check the flag - Purpose: Mark suppression
    if waived {
        // Add the suppression - Purpose: Say which waiver covers it
        result["suppressions"] = json!([{"kind": "external", "justification": format!("Covered by waiver {}.", violation.waiver_reference)}]);
    }
    // Return the result - Purpose: Hand it to the caller
    result
}
// Function sarif_writer_write_sarif takes a report and returns the SARIF document - Purpose: The public entry for SARIF output
// Define a function called sarif_writer_write_sarif - Purpose: Write the whole log
pub fn sarif_writer_write_sarif(report: &BoundaryReport) -> Value {
    // List the four rules - Purpose: Describe each violation type
    let rules: Vec<Value> = ["raw_bypass", "dynamic_batch_statistic", "version_mismatch", "missing_vocabulary_asset"].iter().map(|name| json!({"id": name, "name": name, "shortDescription": {"text": format!("Boundary fault of type {}.", name)}})).collect();
    // Convert the open violations - Purpose: One result per violation
    let mut results: Vec<Value> = report.violations.iter().map(|violation| sarif_writer_result(violation, false)).collect();
    // Convert the waived violations - Purpose: Keep them in the log as suppressed
    results.extend(report.waived_violations.iter().map(|violation| sarif_writer_result(violation, true)));
    // Return the log - Purpose: Follow the SARIF layout
    json!({"$schema": "https://raw.githubusercontent.com/oasis-tcs/sarif-spec/master/Schemata/sarif-schema-2.1.0.json", "version": "2.1.0", "runs": [{"tool": {"driver": {"name": "artifact_boundary_map", "version": TOOL_VERSION, "rules": rules}}, "results": results}]})
}

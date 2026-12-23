// Module boundary_report: assembles the report - Purpose: Hide ordering, counting, and the verdict rule in one place
// Import the analysis type - Purpose: Read the evidence
use crate::analysis_loader::BoundaryAnalysis;
// Import the version gate - Purpose: Run it
use crate::artifact_version_pinning::artifact_version_pinning_compare_digests;
// Import the graph helpers - Purpose: Build and mark the graph
use crate::boundary_graph::{boundary_graph_apply_verdicts, boundary_graph_build_graph};
// Import the data model records - Purpose: Build the report
use crate::boundary_types::{AdmissionVerdict, BoundaryReport, BoundaryViolation, ReportSummary, Waiver};
// Import the digest helpers - Purpose: Fingerprint the report body
use crate::content_digest::{content_digest_canonical_json, content_digest_of_text};
// Import the freeze gate - Purpose: Run it
use crate::freeze_verification::freeze_verification_find_unfrozen_statistics;
// Import the raw bypass gate - Purpose: Run it
use crate::raw_bypass_detection::raw_bypass_detection_find_raw_bypasses;
// Import the declaration check - Purpose: Run it
use crate::split_preprocessing::split_preprocessing_check_declarations;
// Import the waiver function - Purpose: Apply waivers
use crate::waiver_registry::waiver_registry_apply_waivers;
// Define the tool version constant - Purpose: Write the version into every report
pub const TOOL_VERSION: &str = "0.1.0";
// Define the schema version constant - Purpose: Say which schema the report follows
pub const SCHEMA_VERSION: &str = "1.0.0";
// Define a structure called ReportOptions - Purpose: Carry the flags that shape a report
pub struct ReportOptions {
    // Field strict - Purpose: Treat warnings and undetermined findings as blockers
    pub strict: bool,
    // Field as_of_seconds - Purpose: The time against which waivers are judged
    pub as_of_seconds: i64,
    // Field generated_at - Purpose: The text written into the report
    pub generated_at: String,
    // Field maximum_waiver_days - Purpose: The longest a waiver may last
    pub maximum_waiver_days: i64,
    // Field extra_waivers - Purpose: Waivers read from the waiver file
    pub extra_waivers: Vec<Waiver>,
}
// Function boundary_report_digest takes a report and returns the digest of its body without generated_at and report_identifier - Purpose: Give a stable fingerprint for admission and identification
// Define a function called boundary_report_digest - Purpose: Fingerprint the body
pub fn boundary_report_digest(report: &BoundaryReport) -> String {
    // Copy the report - Purpose: Blank the volatile fields without changing the original
    let mut copy = report.clone();
    // Blank generated_at - Purpose: The body must not depend on the time
    copy.generated_at = String::new();
    // Blank the identifier - Purpose: The identifier is made from the rest
    copy.report_identifier = String::new();
    // Return the digest of the canonical JSON - Purpose: One fingerprint for equal bodies
    content_digest_of_text(&content_digest_canonical_json(&serde_json::to_value(&copy).unwrap_or_default()))
}
// Function boundary_report_assemble_report takes an analysis and options and returns the finished report - Purpose: The public entry that runs the gates and judges the boundary
// Define a function called boundary_report_assemble_report - Purpose: Assemble the report
pub fn boundary_report_assemble_report(analysis: &BoundaryAnalysis, options: &ReportOptions) -> BoundaryReport {
    // Create an empty violation list - Purpose: Collect every finding
    let mut violations: Vec<BoundaryViolation> = Vec::new();
    // Run the raw bypass gate - Purpose: Add its findings
    violations.extend(raw_bypass_detection_find_raw_bypasses(analysis));
    // Run the freeze gate - Purpose: Add its findings
    violations.extend(freeze_verification_find_unfrozen_statistics(analysis));
    // Run the version gate - Purpose: Add its findings
    violations.extend(artifact_version_pinning_compare_digests(analysis));
    // Run the declaration check - Purpose: Add its findings
    violations.extend(split_preprocessing_check_declarations(analysis));
    // Sort by identifier - Purpose: Prepare to remove duplicates
    violations.sort_by(|left, right| left.violation_identifier.cmp(&right.violation_identifier));
    // Remove duplicates - Purpose: Report each fault once
    violations.dedup_by(|left, right| left.violation_identifier == right.violation_identifier);
    // Conditional block: strict mode turns every warning into a blocker - Purpose: Unknown means fail under strict mode
    // Check the flag - Purpose: Apply strict mode
    if options.strict {
        // Set every severity to blocker - Purpose: Count warnings as blockers
        for violation in violations.iter_mut() { violation.severity = "blocker".to_string(); }
    }
    // Start with the contract's waivers - Purpose: Apply them
    let mut waivers: Vec<Waiver> = analysis.contract.waivers.clone();
    // Add the waivers from the waiver file - Purpose: Apply them too
    waivers.extend(options.extra_waivers.clone());
    // Apply the waivers - Purpose: Mark covered violations and collect problems
    let findings = waiver_registry_apply_waivers(&mut violations, &waivers, options.as_of_seconds, options.maximum_waiver_days);
    // Split covered from uncovered violations - Purpose: List waived violations separately and never lose them
    let (waived, mut open): (Vec<BoundaryViolation>, Vec<BoundaryViolation>) = violations.into_iter().partition(|violation| !violation.waiver_reference.is_empty());
    // Define the sort key - Purpose: Order by severity, edge, type, then identifier
    let order = |violation: &BoundaryViolation| (if violation.severity == "blocker" { 0 } else { 1 }, violation.edge_reference.clone(), violation.violation_type.clone(), violation.violation_identifier.clone());
    // Sort the open violations - Purpose: Keep output deterministic
    open.sort_by_key(order);
    // Make the waived list mutable - Purpose: Sort it
    let mut waived = waived;
    // Sort the waived violations - Purpose: Keep output deterministic
    waived.sort_by_key(order);
    // Build the graph - Purpose: Carry it in the report
    let mut graph = boundary_graph_build_graph(analysis);
    // Mark the edges - Purpose: Show which handoffs are broken
    boundary_graph_apply_verdicts(&mut graph, &open, &waived);
    // Count unwaived blockers - Purpose: Decide the verdict
    let blockers = open.iter().filter(|violation| violation.severity == "blocker").count() as u64;
    // Count unwaived warnings - Purpose: Report them
    let warnings = open.len() as u64 - blockers;
    // Start the artifact list with the training transform - Purpose: List every artifact read
    let mut records = vec![analysis.training.record.clone()];
    // Add the manifest artifacts - Purpose: List every artifact read
    records.extend(analysis.artifacts.iter().map(|artifact| artifact.record.clone()));
    // Sort the records - Purpose: Keep output deterministic
    records.sort_by(|left, right| left.artifact_identifier.cmp(&right.artifact_identifier));
    // Build the report without an identifier - Purpose: Fingerprint it next
    let mut report = BoundaryReport { schema_version: SCHEMA_VERSION.to_string(), tool_version: TOOL_VERSION.to_string(), report_identifier: String::new(), contract_identifier: analysis.contract.contract_identifier.clone(), generated_at: options.generated_at.clone(), verdict: if blockers > 0 { "fail" } else { "pass" }.to_string(), strict_mode: options.strict, input_artifacts: records, graph, violations: open, waived_violations: waived.clone(), waiver_findings: findings, summary: ReportSummary { blocker_count: blockers, warning_count: warnings, waived_count: waived.len() as u64 } };
    // Compute the identifier from the body - Purpose: Give the report a stable name
    report.report_identifier = boundary_report_digest(&report);
    // Return the report - Purpose: Hand it to the caller
    report
}
// Function boundary_report_admission_verdict takes a report and returns the admission verdict - Purpose: Give deployment systems a short yes or no
// Define a function called boundary_report_admission_verdict - Purpose: Summarize the report
pub fn boundary_report_admission_verdict(report: &BoundaryReport) -> AdmissionVerdict {
    // Allow only when no unwaived blocker remains - Purpose: Apply the admission rule
    let allowed = report.summary.blocker_count == 0;
    // Write the reason - Purpose: Explain the decision in plain words
    let reason = if allowed { "No unwaived blocker was found at the boundary.".to_string() } else { format!("{} unwaived blocker(s) were found at the boundary.", report.summary.blocker_count) };
    // Return the verdict - Purpose: Hand it to the caller
    AdmissionVerdict { allowed, reason, blocker_count: report.summary.blocker_count, warning_count: report.summary.warning_count, contract_identifier: report.contract_identifier.clone(), report_digest: boundary_report_digest(report) }
}

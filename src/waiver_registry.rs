// Module waiver_registry: validates waivers and matches them to violations - Purpose: Let teams record temporary exceptions that always carry an owner, an expiry, and a reason
// Import the data model records - Purpose: Read waivers and write findings
use crate::boundary_types::{BoundaryViolation, Waiver, WaiverFinding};
// Import the date parser - Purpose: Read waiver dates
use crate::clock::clock_parse_instant;
// Import the error helpers - Purpose: Report bad waiver files
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the document parser - Purpose: Read YAML and JSON alike
use crate::boundary_contract::boundary_contract_parse_text;
// Import the validator - Purpose: Check the waiver file shape
use crate::schema_catalog::schema_catalog_validate_document;
// Import the storage helpers - Purpose: Read the file
use crate::storage_adapter::{storage_adapter_read_bytes, StorageAdapter};
// Function waiver_registry_load_waiver_file takes an adapter and a location and returns the waivers in the file - Purpose: Read the optional waivers flag file
// Define a function called waiver_registry_load_waiver_file - Purpose: Load a waiver file
pub fn waiver_registry_load_waiver_file(adapter: &dyn StorageAdapter, location: &str) -> Outcome<Vec<Waiver>> {
    // Read the file with a four megabyte limit - Purpose: Waiver files are small
    let bytes = storage_adapter_read_bytes(adapter, location, 4 * 1024 * 1024)?;
    // Parse the document - Purpose: Turn it into a value
    let document = boundary_contract_parse_text(&String::from_utf8_lossy(&bytes)).map_err(|failure| error_model_new(ErrorKind::InputUnreadable, &format!("The waiver file could not be read: {}.", failure), location, "Check the punctuation of the waiver file."))?;
    // Validate the file - Purpose: Find missing fields
    let problems = schema_catalog_validate_document(&document, "waiver_file");
    // Conditional block: any problem is a schema violation - Purpose: Never apply half a waiver file
    // Check for problems - Purpose: Detect a bad file
    if !problems.is_empty() {
        // Return a schema_violation error - Purpose: Tell the reader what to fix
        return Err(error_model_new(ErrorKind::SchemaViolation, &format!("The waiver file does not follow its schema. {}", problems.iter().take(3).cloned().collect::<Vec<String>>().join(" ")), location, "Run print_schema with the name waiver_file."));
    }
    // Convert the list to waivers - Purpose: Hand typed waivers to the caller
    serde_json::from_value::<Vec<Waiver>>(document["waivers"].clone()).map_err(|failure| error_model_new(ErrorKind::SchemaViolation, &format!("The waivers could not be understood: {}.", failure), location, "Run print_schema with the name waiver_file."))
}
// Function waiver_registry_days_remaining takes a waiver and a time and returns whole days until expiry, negative after expiry, or none when the date is invalid - Purpose: Show how long an exception lasts
// Define a function called waiver_registry_days_remaining - Purpose: Compute the days left
pub fn waiver_registry_days_remaining(waiver: &Waiver, as_of_seconds: i64) -> Option<i64> {
    // Return the floor of the seconds left divided by one day - Purpose: Count only whole days
    Some((clock_parse_instant(&waiver.expires_at)? - as_of_seconds).div_euclid(86400))
}
// Function waiver_registry_finding takes a name, a waiver, and a message and returns a waiver finding - Purpose: Build findings in one way
// Define a function called waiver_registry_finding - Purpose: Build one finding
fn waiver_registry_finding(name: &str, waiver: &Waiver, message: String) -> WaiverFinding {
    // Return the finding - Purpose: Hand it to the caller
    WaiverFinding { finding_name: name.to_string(), waiver_identifier: waiver.waiver_identifier.clone(), message }
}
// Function waiver_registry_apply_waivers takes violations, waivers, the time, and the longest allowed waiver and returns the findings, after marking covered violations - Purpose: Apply only complete, unexpired, short waivers
// Define a function called waiver_registry_apply_waivers - Purpose: Apply waivers
pub fn waiver_registry_apply_waivers(violations: &mut [BoundaryViolation], waivers: &[Waiver], as_of_seconds: i64, maximum_waiver_days: i64) -> Vec<WaiverFinding> {
    // Create an empty finding list - Purpose: Collect waiver problems
    let mut findings: Vec<WaiverFinding> = Vec::new();
    // Loop block: judge each waiver in turn - Purpose: Apply or reject each one
    // For each waiver - Purpose: Judge it
    for waiver in waivers {
        // Parse the creation time - Purpose: Measure the waiver length
        let created = clock_parse_instant(&waiver.created_at);
        // Parse the expiry time - Purpose: Check it has not passed
        let expires = clock_parse_instant(&waiver.expires_at);
        // Conditional block: a waiver missing owner, reason, or valid dates is ignored - Purpose: Waivers must be accountable
        // Check every mandatory part - Purpose: Detect an incomplete waiver
        if waiver.owner.trim().is_empty() || waiver.reason.trim().is_empty() || created.is_none() || expires.is_none() {
            // Add the finding - Purpose: Explain why it was ignored
            findings.push(waiver_registry_finding("waiver_incomplete", waiver, format!("The waiver {} lacks an owner, a reason, or valid creation and expiry dates, so it was ignored.", waiver.waiver_identifier)));
            // Move to the next waiver - Purpose: Ignore this one
            continue;
        }
        // Take the two times - Purpose: Compare them
        let (created_seconds, expires_seconds) = (created.unwrap_or(0), expires.unwrap_or(0));
        // Conditional block: an expired waiver is void - Purpose: Make the violation count again
        // Compare the expiry with the time - Purpose: Detect expiry
        if expires_seconds < as_of_seconds {
            // Add the finding - Purpose: Explain the failure
            findings.push(waiver_registry_finding("waiver_expired", waiver, format!("The waiver {} expired on {}, so its violation counts again.", waiver.waiver_identifier, waiver.expires_at)));
            // Move to the next waiver - Purpose: Ignore this one
            continue;
        }
        // Conditional block: a waiver longer than the maximum is ignored - Purpose: Keep exceptions temporary
        // Compare the length with the maximum - Purpose: Detect an overlong waiver
        if expires_seconds - created_seconds > maximum_waiver_days * 86400 {
            // Add the finding - Purpose: Explain why it was ignored
            findings.push(waiver_registry_finding("waiver_too_long", waiver, format!("The waiver {} lasts longer than the {} days allowed, so it was ignored.", waiver.waiver_identifier, maximum_waiver_days)));
            // Move to the next waiver - Purpose: Ignore this one
            continue;
        }
        // Loop block: mark every violation of the same type on the same edge - Purpose: A waiver never covers a different edge
        // For each violation - Purpose: Check it
        for violation in violations.iter_mut() {
            // Conditional block: matching type and edge are covered - Purpose: Apply the waiver
            // Compare type, edge, and the absence of an earlier waiver - Purpose: Detect coverage
            if violation.violation_type == waiver.violation_type && violation.edge_reference == waiver.edge_reference && violation.waiver_reference.is_empty() {
                // Record the waiver identifier - Purpose: Show what covers the violation
                violation.waiver_reference = waiver.waiver_identifier.clone();
            }
        }
    }
    // Sort the findings - Purpose: Keep output deterministic
    findings.sort_by(|left, right| (&left.waiver_identifier, &left.finding_name).cmp(&(&right.waiver_identifier, &right.finding_name)));
    // Return the findings - Purpose: Hand them to the caller
    findings
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the Chicago style waiver tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import the violation builder - Purpose: Make test violations
    use crate::violation_builder::violation_builder_new;
    // Define a helper that builds a waiver - Purpose: Keep tests short
    fn waiver(owner: &str, expires: &str, edge: &str) -> Waiver {
        // Return the waiver - Purpose: Provide test data
        Waiver { waiver_identifier: "w1".to_string(), violation_type: "raw_bypass".to_string(), edge_reference: edge.to_string(), owner: owner.to_string(), created_at: "2026-12-01T00:00:00Z".to_string(), expires_at: expires.to_string(), reason: "temporary".to_string() }
    }
    // Define a helper that builds one violation - Purpose: Keep tests short
    fn violation() -> Vec<BoundaryViolation> {
        // Return a one item list - Purpose: Provide test data
        vec![violation_builder_new("raw_bypass", "blocker", "signature_to_model:s", "rule", "m", "h", &[], "proven")]
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test with a long name - Purpose: Check every waiver rule
    fn only_complete_unexpired_matching_waivers_apply_and_the_boundary_instant_is_still_valid() {
        // Take the test time - Purpose: Fix the clock
        let now = clock_parse_instant("2026-12-23T00:00:00Z").unwrap();
        // Create a violation - Purpose: Apply a valid waiver to it
        let mut covered = violation();
        // Apply a valid waiver - Purpose: Check the pass path
        assert!(waiver_registry_apply_waivers(&mut covered, &[waiver("owner", "2027-01-01T00:00:00Z", "signature_to_model:s")], now, 90).is_empty());
        // Assert the violation is covered - Purpose: Check matching
        assert_eq!(covered[0].waiver_reference, "w1");
        // Create a violation - Purpose: Apply a waiver for a different edge
        let mut other_edge = violation();
        // Apply a waiver for another edge - Purpose: Check it does not cover
        waiver_registry_apply_waivers(&mut other_edge, &[waiver("owner", "2027-01-01T00:00:00Z", "signature_to_model:other")], now, 90);
        // Assert nothing is covered - Purpose: A waiver never covers a different edge
        assert!(other_edge[0].waiver_reference.is_empty());
        // Create a violation - Purpose: Apply an expired waiver
        let mut expired = violation();
        // Apply an expired waiver - Purpose: Check expiry
        let findings = waiver_registry_apply_waivers(&mut expired, &[waiver("owner", "2026-12-22T00:00:00Z", "signature_to_model:s")], now, 90);
        // Assert the finding - Purpose: Check the name
        assert_eq!(findings[0].finding_name, "waiver_expired");
        // Create a violation - Purpose: Apply a waiver expiring exactly now
        let mut boundary = violation();
        // Apply it - Purpose: Check the exact instant is still valid
        assert!(waiver_registry_apply_waivers(&mut boundary, &[waiver("owner", "2026-12-23T00:00:00Z", "signature_to_model:s")], now, 90).is_empty());
        // Create a violation - Purpose: Apply a waiver with no owner
        let mut anonymous = violation();
        // Assert it is incomplete - Purpose: Owners are mandatory
        assert_eq!(waiver_registry_apply_waivers(&mut anonymous, &[waiver("", "2027-01-01T00:00:00Z", "signature_to_model:s")], now, 90)[0].finding_name, "waiver_incomplete");
        // Create a violation - Purpose: Apply a waiver longer than the maximum
        let mut long = violation();
        // Assert it is too long - Purpose: Waivers stay temporary
        assert_eq!(waiver_registry_apply_waivers(&mut long, &[waiver("owner", "2027-06-01T00:00:00Z", "signature_to_model:s")], now, 90)[0].finding_name, "waiver_too_long");
    }
}

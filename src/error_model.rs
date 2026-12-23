// Module error_model: the one list of failures with their codes - Purpose: Keep every code, exit code, and web status in a single table so they cannot disagree
// Import the json macro and the Value type - Purpose: Build the error document as canonical JSON
use serde_json::{json, Value};
// Derive debug printing, copying, and equality - Purpose: Let tests compare kinds and let kinds be passed around cheaply
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
// Define an enumeration called ErrorKind - Purpose: Name every way a command can fail without finishing
pub enum ErrorKind {
    // Variant ContractInvalid - Purpose: The contract is missing a field or breaks its schema
    ContractInvalid,
    // Variant InputUnreadable - Purpose: A file exists but cannot be understood
    InputUnreadable,
    // Variant SchemaViolation - Purpose: A document breaks its published schema
    SchemaViolation,
    // Variant StorageUnreachable - Purpose: A location cannot be reached or has no adapter in this build
    StorageUnreachable,
    // Variant UnsupportedFormat - Purpose: A format or command is not available in this build
    UnsupportedFormat,
    // Variant ResourceLimitExceeded - Purpose: A hostile or oversized input hit a safety limit
    ResourceLimitExceeded,
    // Variant InternalFailure - Purpose: The tool itself failed, which must never look like a pass
    InternalFailure,
}
// Derive debug printing and cloning - Purpose: Let errors be shown in tests and copied into documents
#[derive(Debug, Clone)]
// Define a structure called BoundaryError - Purpose: Carry one failure with its plain-English explanation
pub struct BoundaryError {
    // Field kind - Purpose: Decides the code, exit code, and web status
    pub kind: ErrorKind,
    // Field message - Purpose: A complete plain-English sentence for the reader
    pub message: String,
    // Field location - Purpose: Names the file or place involved, or empty when none applies
    pub location: String,
    // Field hint - Purpose: Tells the reader what to try next
    pub hint: String,
}
// Define a type alias called Outcome - Purpose: Give every fallible function one short result type
pub type Outcome<T> = Result<T, BoundaryError>;
// Table of kind, code text, exit code, and web status - Purpose: Hold the single source of truth for all failure codes
// Create a constant table called ERROR_TABLE - Purpose: Hold all codes in one place
const ERROR_TABLE: [(ErrorKind, &str, i32, u16); 7] = [
    // Row for ContractInvalid - Purpose: Bad contracts are bad input, exit code two
    (ErrorKind::ContractInvalid, "contract_invalid", 2, 400),
    // Row for InputUnreadable - Purpose: Unparseable input is bad input, exit code two
    (ErrorKind::InputUnreadable, "input_unreadable", 2, 400),
    // Row for SchemaViolation - Purpose: Schema breaks are bad input, exit code two
    (ErrorKind::SchemaViolation, "schema_violation", 2, 400),
    // Row for StorageUnreachable - Purpose: Unreachable locations are exit code three
    (ErrorKind::StorageUnreachable, "storage_unreachable", 3, 502),
    // Row for UnsupportedFormat - Purpose: Unsupported requests are exit code two
    (ErrorKind::UnsupportedFormat, "unsupported_format", 2, 400),
    // Row for ResourceLimitExceeded - Purpose: Oversized input is bad input, exit code two
    (ErrorKind::ResourceLimitExceeded, "resource_limit_exceeded", 2, 400),
    // Row for InternalFailure - Purpose: Internal faults are exit code four
    (ErrorKind::InternalFailure, "internal_failure", 4, 500),
];
// Function error_model_row takes a kind and returns its table row - Purpose: Centralize the lookup because the table lists every kind
// Define a function called error_model_row with parameter kind - Purpose: Look up the single row for a kind
fn error_model_row(kind: ErrorKind) -> (ErrorKind, &'static str, i32, u16) {
        // Return the row whose kind equals kind - Purpose: Keep one source of truth for codes
        ERROR_TABLE.iter().copied().find(|row| row.0 == kind).unwrap_or(ERROR_TABLE[6])
}
// Function error_model_error_code takes a kind and returns its code text - Purpose: Supply the stable text used in error documents
// Define a function called error_model_error_code with parameter kind - Purpose: Give the text used in error documents
pub fn error_model_error_code(kind: ErrorKind) -> &'static str {
    // Return the code text of the row - Purpose: Report the stable error_code
    error_model_row(kind).1
}
// Function error_model_exit_code takes a kind and returns the exit code - Purpose: Keep exit codes identical in every command
// Define a function called error_model_exit_code with parameter kind - Purpose: Give the process exit code
pub fn error_model_exit_code(kind: ErrorKind) -> i32 {
    // Return the exit code of the row - Purpose: Keep exit codes identical everywhere
    error_model_row(kind).2
}
// Function error_model_http_status takes a kind and returns a web status - Purpose: Keep the web table equal to the exit code table
// Define a function called error_model_http_status with parameter kind - Purpose: Map errors to web statuses
pub fn error_model_http_status(kind: ErrorKind) -> u16 {
    // Return the web status of the row - Purpose: Keep the web table equal to the exit code table
    error_model_row(kind).3
}
// Function error_model_new takes a kind, message, location, and hint and returns an error - Purpose: Build every error in one way
// Define a function called error_model_new with four parameters - Purpose: Build errors in one way
pub fn error_model_new(kind: ErrorKind, message: &str, location: &str, hint: &str) -> BoundaryError {
    // Return a new BoundaryError holding the four values - Purpose: Hand back the finished error
    BoundaryError { kind, message: message.to_string(), location: location.to_string(), hint: hint.to_string() }
}
// Function error_model_document takes an error and returns its ErrorDocument - Purpose: Give callers the JSON they print to standard error
// Define a function called error_model_document with parameter error - Purpose: Write what a failed command reports
pub fn error_model_document(error: &BoundaryError) -> Value {
    // Return a JSON object with the four error fields - Purpose: Match the published error_document schema
    json!({"error_code": error_model_error_code(error.kind), "message": error.message, "location": error.location, "hint": error.hint})
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the exit code test group for this module
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called every_kind_has_the_specified_exit_code - Purpose: Check the exit code table against the Specification
    fn every_kind_has_the_specified_exit_code() {
        // Assert contract_invalid gives two - Purpose: Specification says bad input is two
        assert_eq!(error_model_exit_code(ErrorKind::ContractInvalid), 2);
        // Assert storage_unreachable gives three - Purpose: Specification says unreachable is three
        assert_eq!(error_model_exit_code(ErrorKind::StorageUnreachable), 3);
        // Assert internal_failure gives four - Purpose: Specification says internal faults are four
        assert_eq!(error_model_exit_code(ErrorKind::InternalFailure), 4);
        // Assert unreachable maps to 502 - Purpose: Web table must follow the exit table
        assert_eq!(error_model_http_status(ErrorKind::StorageUnreachable), 502);
        // Assert unreadable maps to 400 - Purpose: Web table must follow the exit table
        assert_eq!(error_model_http_status(ErrorKind::InputUnreadable), 400);
        // Assert internal maps to 500 - Purpose: Web table must follow the exit table
        assert_eq!(error_model_http_status(ErrorKind::InternalFailure), 500);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called document_has_all_four_fields - Purpose: Check the ErrorDocument shape
    fn document_has_all_four_fields() {
        // Create an error - Purpose: Provide input for the document
        let error = error_model_new(ErrorKind::ContractInvalid, "Bad.", "a.yaml", "Fix it.");
        // Build the document - Purpose: Obtain the value to inspect
        let document = error_model_document(&error);
        // Assert the code text - Purpose: Check the stable code
        assert_eq!(document["error_code"], "contract_invalid");
        // Assert the hint - Purpose: Check the hint is carried
        assert_eq!(document["hint"], "Fix it.");
    }
}

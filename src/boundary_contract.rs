// Module boundary_contract: loads and validates the contract - Purpose: Hide the contract file formats so the rest of the tool sees one checked record
// Import the contract record - Purpose: Return the parsed contract
use crate::boundary_types::BoundaryContract;
// Import the error helpers - Purpose: Report bad contracts in the shared form
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the validator - Purpose: Check the contract against its published schema
use crate::schema_catalog::schema_catalog_validate_document;
// Import the storage helpers - Purpose: Read the contract file
use crate::storage_adapter::{storage_adapter_read_bytes, StorageAdapter};
// Import the strict YAML reader - Purpose: Enforce the repeated key rule in the one place YAML is read
use crate::strict_yaml_reader::strict_yaml_reader_parse_at;
// Import the strict JSON checker - Purpose: Enforce the repeated key rule in the one place JSON is read
use crate::strict_json_checker::strict_json_checker_check_text_at;
// Import the JSON value type - Purpose: Hold the parsed document before checking it
use serde_json::Value;
// Function boundary_contract_parse_text takes text and returns a JSON value read from YAML or JSON - Purpose: Accept both formats everywhere a whole file is read
// Define a function called boundary_contract_parse_text - Purpose: Parse one document
pub fn boundary_contract_parse_text(text: &str) -> Result<Value, String> {
    // Parse with no lines before the text - Purpose: Positions count from the top of the file
    boundary_contract_parse_text_at(text, 0)
}
// Function boundary_contract_parse_text_at takes text and the number of lines before it in its file and returns a JSON value read from YAML or JSON - Purpose: Let a part of a multi document file report positions in the whole file
// Define a function called boundary_contract_parse_text_at - Purpose: Parse one part of a document
pub fn boundary_contract_parse_text_at(text: &str, lines_before: usize) -> Result<Value, String> {
    // Conditional block: text that starts with a brace is read as JSON, anything else as YAML - Purpose: Give JSON its strict parser and YAML its friendly one
    // Check the first character - Purpose: Choose the parser
    if text.trim_start().starts_with('{') {
        // Refuse an object that repeats a key before parsing - Purpose: The JSON parser would silently keep the last value
        strict_json_checker_check_text_at(text, lines_before)?;
        // Parse as JSON - Purpose: Read JSON documents exactly
        return serde_json::from_str::<Value>(text).map_err(|failure| failure.to_string());
    }
    // Parse as YAML through the strict reader - Purpose: Read YAML documents and refuse a mapping that repeats a key
    strict_yaml_reader_parse_at(text, lines_before)
}
// Function boundary_contract_load_contract takes an adapter and a location and returns the validated contract - Purpose: The public entry for contract loading
// Define a function called boundary_contract_load_contract - Purpose: Load a contract or explain why not
pub fn boundary_contract_load_contract(adapter: &dyn StorageAdapter, location: &str) -> Outcome<BoundaryContract> {
    // Read the file with a four megabyte limit - Purpose: Contracts are small, so refuse huge files
    let bytes = storage_adapter_read_bytes(adapter, location, 4 * 1024 * 1024)?;
    // Convert the bytes to text - Purpose: Reject binary files
    let text = String::from_utf8(bytes).map_err(|_| error_model_new(ErrorKind::ContractInvalid, "The contract is not valid UTF-8 text.", location, "Save the contract as plain UTF-8 text."))?;
    // Parse the text - Purpose: Turn it into a value
    let document = boundary_contract_parse_text(&text).map_err(|failure| error_model_new(ErrorKind::ContractInvalid, &format!("The contract could not be read as YAML or JSON: {}.", failure), location, "Check the punctuation and indentation of the contract."))?;
    // Validate against the published schema - Purpose: Find missing or misspelled fields
    let problems = schema_catalog_validate_document(&document, "boundary_contract");
    // Conditional block: any problem makes the contract invalid - Purpose: Never judge a boundary against a broken promise
    // Check for problems - Purpose: Detect an invalid contract
    if !problems.is_empty() {
        // Take the first three problems - Purpose: Keep the message short
        let shown: Vec<String> = problems.iter().take(3).cloned().collect();
        // Return a contract_invalid error - Purpose: Tell the reader what to fix
        return Err(error_model_new(ErrorKind::ContractInvalid, &format!("The contract does not follow its schema. {}", shown.join(" ")), location, "Run print_schema with the name boundary_contract to see what a contract must contain."));
    }
    // Convert the value to the contract record - Purpose: Hand a typed contract to the caller
    serde_json::from_value(document).map_err(|failure| error_model_new(ErrorKind::ContractInvalid, &format!("The contract could not be understood: {}.", failure), location, "Run print_schema with the name boundary_contract."))
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the contract loading tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import the local adapter - Purpose: Read real files
    use crate::local_folder_adapter::LocalFolderAdapter;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test with a long name - Purpose: Check loading and rejection
    fn yaml_and_json_load_and_a_missing_field_is_rejected() {
        // Create a temporary folder - Purpose: Provide real files
        let directory = tempfile::tempdir().unwrap();
        // Write a valid YAML contract - Purpose: Provide a passing example
        let yaml = "contract_identifier: c\nexpected_input_stage: raw_bytes\nstate_policy: frozen_only\nrequired_artifact_location: t\nraw_column_names: [a]\ntransformed_column_names: [b]\n";
        // Save it - Purpose: Provide the file
        std::fs::write(directory.path().join("c.yaml"), yaml).unwrap();
        // Save the same contract as JSON - Purpose: Provide the JSON form
        std::fs::write(directory.path().join("c.json"), "{\"contract_identifier\":\"c\",\"expected_input_stage\":\"raw_bytes\",\"state_policy\":\"frozen_only\",\"required_artifact_location\":\"t\",\"raw_column_names\":[\"a\"],\"transformed_column_names\":[\"b\"]}").unwrap();
        // Save a contract missing its identifier - Purpose: Provide a failing example
        std::fs::write(directory.path().join("bad.yaml"), yaml.replace("contract_identifier: c\n", "")).unwrap();
        // Take the folder path - Purpose: Build locations
        let base = directory.path().to_str().unwrap();
        // Load the YAML contract - Purpose: Check YAML loading
        let from_yaml = boundary_contract_load_contract(&LocalFolderAdapter, &format!("{}/c.yaml", base)).unwrap();
        // Load the JSON contract - Purpose: Check JSON loading
        let from_json = boundary_contract_load_contract(&LocalFolderAdapter, &format!("{}/c.json", base)).unwrap();
        // Assert both forms give the same contract - Purpose: Prove the formats are equivalent
        assert_eq!(from_yaml, from_json);
        // Assert the default scope name - Purpose: Check the serde default
        assert_eq!(from_yaml.transform_scope_name, "transform_features_layer");
        // Load the broken contract - Purpose: Check rejection
        let failure = boundary_contract_load_contract(&LocalFolderAdapter, &format!("{}/bad.yaml", base)).unwrap_err();
        // Assert the error kind - Purpose: Check the contract_invalid code
        assert_eq!(failure.kind, ErrorKind::ContractInvalid);
        // Assert the message names the missing field - Purpose: Check readable diagnostics
        assert!(failure.message.contains("contract_identifier"));
    }
}

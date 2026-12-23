// Module schema_catalog: holds the published JSON schemas and checks documents against them - Purpose: Hide where schemas live and how validation works so every output can be proven valid
// Import the JSON value type - Purpose: Walk documents and schemas
use serde_json::Value;
// Define the list of published schema names - Purpose: Match the names the Specification lists for print_schema
pub const SCHEMA_NAMES: [&str; 8] = ["boundary_contract", "boundary_graph", "boundary_report", "artifact_declaration", "runtime_manifest_description", "admission_verdict", "waiver_file", "error_document"];
// Function schema_catalog_schema_text takes a schema name and returns the schema text or none - Purpose: Serve the published schema files compiled into the program
// Define a function called schema_catalog_schema_text - Purpose: Look a schema up by name
pub fn schema_catalog_schema_text(name: &str) -> Option<&'static str> {
    // Match block: pick the embedded file for the name - Purpose: Keep schemas in the program so no file is needed at run time
    // Select by name - Purpose: Choose the file
    match name {
        // The contract schema - Purpose: Validate contracts
        "boundary_contract" => Some(include_str!("../schemas/boundary_contract.json")),
        // The graph schema - Purpose: Validate graphs
        "boundary_graph" => Some(include_str!("../schemas/boundary_graph.json")),
        // The report schema - Purpose: Validate reports
        "boundary_report" => Some(include_str!("../schemas/boundary_report.json")),
        // The declaration schema - Purpose: Validate declarations
        "artifact_declaration" => Some(include_str!("../schemas/artifact_declaration.json")),
        // The neutral manifest schema - Purpose: Validate neutral manifests
        "runtime_manifest_description" => Some(include_str!("../schemas/runtime_manifest_description.json")),
        // The admission schema - Purpose: Validate admission verdicts
        "admission_verdict" => Some(include_str!("../schemas/admission_verdict.json")),
        // The waiver file schema - Purpose: Validate waiver files
        "waiver_file" => Some(include_str!("../schemas/waiver_file.json")),
        // The error document schema - Purpose: Validate error documents
        "error_document" => Some(include_str!("../schemas/error_document.json")),
        // Any other name is unknown - Purpose: Let print_schema report it
        _ => None,
    }
}
// Function schema_catalog_type_matches takes a value and a type name and says whether they agree - Purpose: Check the type keyword
// Define a function called schema_catalog_type_matches - Purpose: Compare one value with one type name
fn schema_catalog_type_matches(value: &Value, type_name: &str) -> bool {
    // Match block: select by type name - Purpose: Apply the JSON Schema meaning of each name
    // Select by type name - Purpose: Choose the test
    match type_name {
        // Strings - Purpose: Text values
        "string" => value.is_string(),
        // Integers - Purpose: Whole numbers
        "integer" => value.is_i64() || value.is_u64(),
        // Numbers - Purpose: Any number
        "number" => value.is_number(),
        // Booleans - Purpose: True or false
        "boolean" => value.is_boolean(),
        // Arrays - Purpose: Lists
        "array" => value.is_array(),
        // Objects - Purpose: Records
        "object" => value.is_object(),
        // Null - Purpose: Absent values
        "null" => value.is_null(),
        // Unknown type names never match - Purpose: Fail closed
        _ => false,
    }
}
// Function schema_catalog_check takes a value, a schema, the root schema, a path, and a problem list and adds every problem found - Purpose: Validate recursively with the supported keywords
// Define a function called schema_catalog_check - Purpose: Validate one value against one schema
fn schema_catalog_check(value: &Value, schema: &Value, root: &Value, path: &str, problems: &mut Vec<String>) {
    // Conditional block: a reference is replaced by the schema it names - Purpose: Support the shared definitions
    // Look for a reference - Purpose: Follow it
    if let Some(reference) = schema.get("$ref").and_then(|text| text.as_str()) {
        // Resolve the local reference - Purpose: Find the shared definition
        let target = root.pointer(reference.trim_start_matches('#'));
        // Conditional block: a missing target is a problem of the schema itself - Purpose: Never accept silently
        // Check the target exists - Purpose: Validate against it
        if let Some(found) = target {
            // Validate against the target - Purpose: Apply the shared definition
            schema_catalog_check(value, found, root, path, problems);
        // Otherwise the reference is broken - Purpose: Report it
        } else {
            // Add a problem - Purpose: Surface the broken schema
            problems.push(format!("At {} the schema refers to {} which does not exist.", path, reference));
        }
        // Stop here - Purpose: The reference replaced the schema
        return;
    }
    // Conditional block: the type keyword may be one name or a list of names - Purpose: Check the type first
    // Look for the type keyword - Purpose: Check it
    if let Some(type_value) = schema.get("type") {
        // Collect the allowed names - Purpose: Treat both forms alike
        let names: Vec<&str> = match type_value { Value::String(single) => vec![single.as_str()], Value::Array(many) => many.iter().filter_map(|item| item.as_str()).collect(), _ => vec![] };
        // Conditional block: no allowed type matches - Purpose: Report the wrong type and stop descending
        // Test every allowed name - Purpose: Detect a wrong type
        if !names.iter().any(|name| schema_catalog_type_matches(value, name)) {
            // Add a problem - Purpose: Tell the reader what was expected
            problems.push(format!("At {} the value should be of type {}.", path, names.join(" or ")));
            // Stop here - Purpose: Deeper checks would only add noise
            return;
        }
    }
    // Conditional block: the value must be one of the listed choices - Purpose: Check the enum keyword
    // Look for the enum keyword - Purpose: Check it
    if let Some(choices) = schema.get("enum").and_then(|list| list.as_array()) {
        // Conditional block: the value is not among the choices - Purpose: Report the bad choice
        // Test membership - Purpose: Detect a bad choice
        if !choices.contains(value) {
            // Add a problem - Purpose: Tell the reader the value is not allowed
            problems.push(format!("At {} the value {} is not one of the allowed choices.", path, value));
        }
    }
    // Conditional block: minimum length applies to text - Purpose: Reject empty required text
    // Look for minLength on text - Purpose: Check it
    if let (Some(minimum), Some(text)) = (schema.get("minLength").and_then(|number| number.as_u64()), value.as_str()) {
        // Conditional block: the text is too short - Purpose: Report it
        // Compare lengths - Purpose: Detect empty text
        if (text.chars().count() as u64) < minimum {
            // Add a problem - Purpose: Tell the reader a value is missing
            problems.push(format!("At {} the text must not be empty.", path));
        }
    }
    // Check object keywords - Purpose: Descend into records
    schema_catalog_check_object(value, schema, root, path, problems);
    // Conditional block: arrays check their items - Purpose: Descend into lists
    // Look for items on an array - Purpose: Check each element
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        // Loop block: validate each element against the item schema - Purpose: Find the exact bad element
        // For each element - Purpose: Check it
        for (index, element) in list.iter().enumerate() {
            // Validate the element - Purpose: Report problems with the element path
            schema_catalog_check(element, items, root, &format!("{}/{}", path, index), problems);
        }
    }
}
// Function schema_catalog_check_object takes a value, a schema, the root, a path, and a problem list and checks the object keywords - Purpose: Check required, properties, and additionalProperties
// Define a function called schema_catalog_check_object - Purpose: Validate a record
fn schema_catalog_check_object(value: &Value, schema: &Value, root: &Value, path: &str, problems: &mut Vec<String>) {
    // Take the value as a record or stop - Purpose: Only records have these keywords
    let Some(map) = value.as_object() else { return };
    // Loop block: each required key must be present - Purpose: Reject documents with missing fields
    // For each required key - Purpose: Check it
    for required in schema.get("required").and_then(|list| list.as_array()).cloned().unwrap_or_default() {
        // Take the key text - Purpose: Look it up
        let key = required.as_str().unwrap_or("");
        // Conditional block: the key is absent - Purpose: Report the missing field
        // Test presence - Purpose: Detect the missing field
        if !map.contains_key(key) {
            // Add a problem - Purpose: Name the missing field
            problems.push(format!("At {} the required field {} is missing.", path, key));
        }
    }
    // Take the declared properties - Purpose: Validate known keys and find unknown ones
    let properties = schema.get("properties").and_then(|found| found.as_object());
    // Loop block: each present key is checked against its property schema or refused when unknown - Purpose: Catch typos in field names
    // For each key and value - Purpose: Check it
    for (key, item) in map {
        // Match block: known keys are validated and unknown keys depend on additionalProperties - Purpose: Apply the keywords
        // Look the key up - Purpose: Choose the action
        match properties.and_then(|declared| declared.get(key)) {
            // Validate a known key - Purpose: Check its value
            Some(property_schema) => schema_catalog_check(item, property_schema, root, &format!("{}/{}", path, key), problems),
            // Refuse an unknown key - Purpose: Fail closed on typos
            None if schema.get("additionalProperties") == Some(&Value::Bool(false)) => problems.push(format!("At {} the field {} is not allowed.", path, key)),
            // Accept an unknown key - Purpose: The schema allows extras
            None => {}
        }
    }
}
// Function schema_catalog_validate_document takes a document and a schema name and returns the list of problems, empty when valid - Purpose: Prove that outputs and inputs obey their published schema
// Define a function called schema_catalog_validate_document - Purpose: Validate by schema name
pub fn schema_catalog_validate_document(document: &Value, name: &str) -> Vec<String> {
    // Find the schema text or report it unknown - Purpose: Fail clearly on bad names
    let Some(text) = schema_catalog_schema_text(name) else { return vec![format!("There is no schema named {}.", name)] };
    // Parse the schema - Purpose: Read it as JSON
    let root: Value = serde_json::from_str(text).unwrap_or(Value::Null);
    // Create an empty problem list - Purpose: Collect the problems
    let mut problems: Vec<String> = Vec::new();
    // Validate the document - Purpose: Fill the problem list
    schema_catalog_check(document, &root, &root, "", &mut problems);
    // Return the problems - Purpose: Hand them to the caller
    problems
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the schema test group
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import the json macro - Purpose: Write test documents inline
    use serde_json::json;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test with a long name - Purpose: Check the catalog and the validator
    fn every_published_schema_is_valid_json_and_bad_documents_fail() {
        // Loop block: every named schema must parse - Purpose: Make sure none is broken
        // For each schema name - Purpose: Check it
        for name in SCHEMA_NAMES {
            // Assert it parses - Purpose: Catch typos in schema files
            assert!(serde_json::from_str::<Value>(schema_catalog_schema_text(name).unwrap()).is_ok(), "schema {} must parse", name);
        }
        // Create a valid error document - Purpose: Provide a passing example
        let good = json!({"error_code": "contract_invalid", "message": "m", "location": "l", "hint": "h"});
        // Assert it validates - Purpose: Check the pass path
        assert!(schema_catalog_validate_document(&good, "error_document").is_empty());
        // Create a document with a bad choice, a bad type, a missing field, and an extra field - Purpose: Provide a failing example
        let bad = json!({"error_code": "nonsense", "message": 5, "extra": 1});
        // Assert at least four problems are found - Purpose: Check the fail path
        assert!(schema_catalog_validate_document(&bad, "error_document").len() >= 4);
        // Assert an unknown schema name is reported - Purpose: Fail closed
        assert!(!schema_catalog_validate_document(&json!({}), "no_such_schema").is_empty());
    }
}

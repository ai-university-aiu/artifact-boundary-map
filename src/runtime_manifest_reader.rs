// Module runtime_manifest_reader: reads Kubernetes, Cloud Run, and neutral deployment manifests - Purpose: Find the attached artifacts and their expected digests whatever the deployment format
// Import the document parser - Purpose: Read YAML and JSON alike
use crate::boundary_contract::boundary_contract_parse_text_at;
// Import the error helpers - Purpose: Report unreadable manifests
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Import the refusal recognizer - Purpose: Tell a repeated key refusal from an ignorable part
use crate::strict_yaml_reader::strict_yaml_reader_is_repeated_key_refusal;
// Import the JSON checker - Purpose: Recognize its refusal and check the annotation text
use crate::strict_json_checker::{strict_json_checker_check_text_at, strict_json_checker_is_refusal};
// Import the validator - Purpose: Check the artifact list shape
use crate::schema_catalog::schema_catalog_validate_document;
// Import the storage helpers - Purpose: Read the manifest and resolve neighbours
use crate::storage_adapter::{storage_adapter_read_bytes, storage_adapter_resolve, StorageAdapter};
// Import the JSON helpers - Purpose: Build and inspect documents
use serde_json::{json, Value};
// Define the annotation key constant - Purpose: Name the annotation that lists attached artifacts in Kubernetes and Cloud Run manifests
pub const ANNOTATION_KEY: &str = "artifact-boundary-map/artifacts";
// Derive printing, cloning, and equality - Purpose: Let tests compare manifests
#[derive(Debug, Clone, PartialEq)]
// Define a structure called ManifestArtifact - Purpose: One artifact a manifest attaches to the serving runtime
pub struct ManifestArtifact {
    // Field artifact_identifier - Purpose: Name the artifact
    pub artifact_identifier: String,
    // Field artifact_kind - Purpose: Say what kind it is
    pub artifact_kind: String,
    // Field location - Purpose: Keep the location exactly as written
    pub location: String,
    // Field resolved_location - Purpose: The location to read, resolved against the manifest folder
    pub resolved_location: String,
    // Field expected_digest - Purpose: The byte digest the manifest promises, or empty
    pub expected_digest: String,
}
// Derive printing, cloning, and equality - Purpose: Let tests compare manifests
#[derive(Debug, Clone, PartialEq)]
// Define a structure called RuntimeManifest - Purpose: What the tool needs from any manifest format
pub struct RuntimeManifest {
    // Field runtime - Purpose: Say which serving runtime loads the artifacts
    pub runtime: String,
    // Field artifacts - Purpose: List the attached artifacts
    pub artifacts: Vec<ManifestArtifact>,
}
// Function runtime_manifest_reader_runtime_from_image takes an image name and returns the runtime it implies - Purpose: Infer the runtime from the container image when no annotation says
// Define a function called runtime_manifest_reader_runtime_from_image - Purpose: Classify the image
fn runtime_manifest_reader_runtime_from_image(image: &str) -> &'static str {
    // Conditional block: known image families map to runtimes - Purpose: Recognize the common servers
    // Choose the runtime by image name - Purpose: Fall back to a custom server when nothing matches
    if image.contains("tensorflow/serving") { "tf_serving" } else if image.contains("tritonserver") { "triton" } else if image.contains("torchserve") { "torchserve" } else if image.contains("onnxruntime") { "onnx_runtime" } else { "custom_fastapi" }
}
// Function runtime_manifest_reader_from_platform_document takes one Kubernetes or Cloud Run document and returns its runtime and artifact list value - Purpose: Read the shared layout of both formats
// Define a function called runtime_manifest_reader_from_platform_document - Purpose: Convert a platform document to the neutral shape
fn runtime_manifest_reader_from_platform_document(document: &Value) -> Option<Value> {
    // Take the kind - Purpose: Check it is a workload
    let kind = document.get("kind")?.as_str()?;
    // Take the API version - Purpose: Tell Cloud Run from Kubernetes
    let api = document.get("apiVersion")?.as_str()?;
    // Decide whether this is a workload we read - Purpose: Skip services, config maps, and other documents
    let workload = ["Deployment", "StatefulSet", "DaemonSet", "Pod"].contains(&kind) || (kind == "Service" && api.contains("serving.knative.dev"));
    // Conditional block: other documents are ignored - Purpose: Only workloads attach artifacts
    // Check the flag - Purpose: Skip non-workloads
    if !workload {
        // Return none - Purpose: Ignore the document
        return None;
    }
    // Create an empty artifact list - Purpose: Collect from both annotation places
    let mut artifacts: Vec<Value> = Vec::new();
    // Loop block: read the annotation from the workload and from its pod template - Purpose: Support both placements
    // For each annotation place - Purpose: Look in both
    for pointer in ["/metadata/annotations", "/spec/template/metadata/annotations"] {
        // Conditional block: if the annotation holds a JSON list, add its entries not seen before - Purpose: Merge without duplicates
        // Look for the annotation text - Purpose: Read it
        if let Some(text) = document.pointer(pointer).and_then(|found| found.get(ANNOTATION_KEY)).and_then(|value| value.as_str()) {
            // Loop block: for each entry, add it when new - Purpose: Deduplicate by artifact identifier
            // For each entry - Purpose: Check it
            for entry in serde_json::from_str::<Vec<Value>>(text).unwrap_or_default() {
                // Conditional block: skip identifiers already collected - Purpose: List each artifact once
                // Check for a duplicate - Purpose: Avoid doubles
                if !artifacts.iter().any(|known| known.get("artifact_identifier") == entry.get("artifact_identifier")) {
                    // Add the entry - Purpose: Collect it
                    artifacts.push(entry);
                }
            }
        }
    }
    // Take the first container image - Purpose: Infer the runtime
    let image = document.pointer("/spec/template/spec/containers/0/image").and_then(|found| found.as_str()).unwrap_or("");
    // Take the runtime annotation or infer it from the image - Purpose: Let teams override the guess
    let runtime = document.pointer("/metadata/annotations/artifact-boundary-map~1runtime").and_then(|found| found.as_str()).unwrap_or_else(|| runtime_manifest_reader_runtime_from_image(image)).to_string();
    // Return the neutral shape - Purpose: Share the rest of the reading
    Some(json!({"runtime": runtime, "artifacts": artifacts}))
}
// Function runtime_manifest_reader_refuse_repeated_annotation_keys takes a document and a location and refuses an annotation whose JSON text repeats a key - Purpose: Keep a refusal from being hidden by the lenient reading of the annotation
// Define a function called runtime_manifest_reader_refuse_repeated_annotation_keys - Purpose: Check both annotation places
fn runtime_manifest_reader_refuse_repeated_annotation_keys(document: &Value, location: &str) -> Outcome<()> {
    // Loop block: look in the workload and in its pod template - Purpose: The same places the reader uses
    // For each annotation place - Purpose: Check both
    for pointer in ["/metadata/annotations", "/spec/template/metadata/annotations"] {
        // Conditional block: only a text annotation holds JSON - Purpose: Skip places without the annotation
        // Look for the annotation text - Purpose: Read it
        if let Some(text) = document.pointer(pointer).and_then(|found| found.get(ANNOTATION_KEY)).and_then(|value| value.as_str()) {
            // Check the text and turn a refusal into an error - Purpose: A refused document must produce no result at all
            strict_json_checker_check_text_at(text, 0).map_err(|failure| error_model_new(ErrorKind::InputUnreadable, &format!("The manifest could not be read: the annotation {} holds JSON in which {}.", ANNOTATION_KEY, failure), location, "Remove or rename the repeated key so every key in an object appears once."))?;
        }
    }
    // Return success - Purpose: No annotation repeats a key
    Ok(())
}
// Function runtime_manifest_reader_read_manifest takes an adapter and a location and returns the manifest - Purpose: The public entry for reading any supported manifest
// Define a function called runtime_manifest_reader_read_manifest - Purpose: Read a manifest
pub fn runtime_manifest_reader_read_manifest(adapter: &dyn StorageAdapter, location: &str) -> Outcome<RuntimeManifest> {
    // Read the file with a four megabyte limit - Purpose: Manifests are small
    let bytes = storage_adapter_read_bytes(adapter, location, 4 * 1024 * 1024)?;
    // Convert to text - Purpose: Parse it
    let text = String::from_utf8_lossy(&bytes).to_string();
    // Create an empty result - Purpose: Hold the first usable document
    let mut neutral: Option<Value> = None;
    // Create a counter of the lines before the current part - Purpose: Report positions in the whole file
    let mut lines_before: usize = 0;
    // Loop block: split multi-document YAML at lines of three dashes and read each part - Purpose: Support files that hold several Kubernetes objects
    // For each document part - Purpose: Read it
    for part in text.split("\n---") {
        // Parse the part - Purpose: Read this document of the file
        let parsed = boundary_contract_parse_text_at(part.trim_start_matches("---"), lines_before);
        // Count the lines of this part and its separator - Purpose: The next part starts after them
        lines_before += part.matches('\n').count() + 1;
        // Conditional block: a repeated key is refused, never skipped - Purpose: A refused document must produce no result at all
        // Check for the repeated key refusal - Purpose: Stop before any manifest is produced
        if let Err(failure) = &parsed && (strict_yaml_reader_is_repeated_key_refusal(failure) || strict_json_checker_is_refusal(failure)) { return Err(error_model_new(ErrorKind::InputUnreadable, &format!("The manifest could not be read: {}.", failure), location, "Remove or rename the repeated key so every key in a mapping appears once.")); }
        // Take the document or skip the part - Purpose: Ignore blank and unreadable parts as before
        let Ok(document) = parsed else { continue };
        // Refuse a repeated key inside the annotation text - Purpose: The annotation is JSON inside a string, and its unreadable entries used to be skipped silently
        runtime_manifest_reader_refuse_repeated_annotation_keys(&document, location)?;
        // Conditional block: a neutral description has runtime and artifacts and no apiVersion - Purpose: Recognize the neutral format
        // Choose the neutral reading or convert a platform document - Purpose: Support all three formats
        let candidate = if document.get("apiVersion").is_none() && document.get("artifacts").is_some() { Some(document.clone()) } else { runtime_manifest_reader_from_platform_document(&document) };
        // Conditional block: keep the first usable candidate - Purpose: Use one workload per manifest
        // Check that none was kept - Purpose: Keep the first
        if neutral.is_none() {
            // Keep the candidate - Purpose: Use it
            neutral = candidate;
        }
    }
    // Take the document or report an unsupported format - Purpose: Fail closed on unknown manifests
    let Some(document) = neutral else { return Err(error_model_new(ErrorKind::UnsupportedFormat, "The manifest is not a Kubernetes workload, a Cloud Run service, or a neutral runtime manifest description.", location, "Use one of the three supported manifest formats.")) };
    // Validate the neutral shape - Purpose: Reject incomplete artifact entries
    let problems = schema_catalog_validate_document(&document, "runtime_manifest_description");
    // Conditional block: any problem is a schema violation - Purpose: Never read half a manifest
    // Check for problems - Purpose: Detect a bad manifest
    if !problems.is_empty() {
        // Return a schema_violation error - Purpose: Tell the reader what to fix
        return Err(error_model_new(ErrorKind::SchemaViolation, &format!("The manifest does not follow the runtime manifest description. {}", problems.iter().take(3).cloned().collect::<Vec<String>>().join(" ")), location, "Run print_schema with the name runtime_manifest_description."));
    }
    // Define a helper that reads a text field - Purpose: Keep the mapping short
    let text_of = |item: &Value, key: &str| item.get(key).and_then(|found| found.as_str()).unwrap_or("").to_string();
    // Convert each entry - Purpose: Build typed artifacts with resolved locations
    let artifacts: Vec<ManifestArtifact> = document["artifacts"].as_array().cloned().unwrap_or_default().iter().map(|item| ManifestArtifact { artifact_identifier: text_of(item, "artifact_identifier"), artifact_kind: text_of(item, "artifact_kind"), location: text_of(item, "location"), resolved_location: storage_adapter_resolve(location, &text_of(item, "location")), expected_digest: text_of(item, "expected_digest") }).collect();
    // Return the manifest - Purpose: Hand it to the caller
    Ok(RuntimeManifest { runtime: text_of(&document, "runtime"), artifacts })
}

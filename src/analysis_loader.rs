// Module analysis_loader: reads every artifact that the contract and manifest name - Purpose: Gather all the evidence once, so that the gates are pure functions of it
// Import the declaration reader - Purpose: Read declared pipelines
use crate::artifact_declaration_reader::artifact_declaration_reader_read_declaration;
// Import the contract loader - Purpose: Load the promise
use crate::boundary_contract::boundary_contract_load_contract;
// Import the matcher - Purpose: Recognise an unscoped transform
use crate::embedded_transform_matcher::embedded_transform_matcher_mark;
// Import the data model records - Purpose: Build artifact records
use crate::boundary_types::{ArtifactRecord, BoundaryContract};
// Import the result type - Purpose: Return failures in the shared form
use crate::error_model::Outcome;
// Import the summary type - Purpose: Hold what readers found
use crate::model_summary::ModelSummary;
// Import the ONNX reader - Purpose: Read ONNX models
use crate::onnx_model_reader::onnx_model_reader_read_onnx_model;
// Import the limits type - Purpose: Bound sizes
use crate::resource_limits::ResourceLimits;
// Import the manifest reader - Purpose: Find the attached artifacts
use crate::runtime_manifest_reader::{runtime_manifest_reader_read_manifest, ManifestArtifact};
// Import the SavedModel reader - Purpose: Read TensorFlow models
use crate::saved_model_reader::saved_model_reader_read_saved_model;
// Import the storage helpers - Purpose: Digest plain files and resolve locations
use crate::storage_adapter::{storage_adapter_choose_adapter, storage_adapter_digest_location, storage_adapter_resolve, StorageAdapter};
// Import the transform reader - Purpose: Read tf.transform exports
use crate::transform_function_reader::transform_function_reader_read_transform_function;
// Define a structure called LoadedArtifact - Purpose: One artifact after reading
pub struct LoadedArtifact {
    // Field identifier - Purpose: Name the artifact
    pub identifier: String,
    // Field kind - Purpose: Say what kind it is
    pub kind: String,
    // Field written_location - Purpose: Keep the location as written
    pub written_location: String,
    // Field expected_digest - Purpose: The byte digest the manifest promises, or empty
    pub expected_digest: String,
    // Field present - Purpose: Say whether the files exist
    pub present: bool,
    // Field summary - Purpose: The model description for graph artifacts
    pub summary: Option<ModelSummary>,
    // Field record - Purpose: The record written into reports
    pub record: ArtifactRecord,
}
// Define a structure called BoundaryAnalysis - Purpose: Everything the gates need
pub struct BoundaryAnalysis {
    // Field contract - Purpose: The promise being judged
    pub contract: BoundaryContract,
    // Field runtime - Purpose: The serving runtime from the manifest
    pub runtime: String,
    // Field training - Purpose: The training transform function
    pub training: LoadedArtifact,
    // Field training_digest - Purpose: The transform digest that serving must match
    pub training_digest: String,
    // Field artifacts - Purpose: The artifacts the manifest attaches
    pub artifacts: Vec<LoadedArtifact>,
}
// Define a structure called LoaderRequest - Purpose: The inputs of verify_boundary that concern loading
pub struct LoaderRequest {
    // Field contract_location - Purpose: Where the contract is
    pub contract_location: String,
    // Field manifest_location - Purpose: Where the runtime manifest is
    pub manifest_location: String,
    // Field saved_model_override - Purpose: Replace the serving model
    pub saved_model_override: Option<String>,
    // Field transform_function_override - Purpose: Replace the training transform location
    pub transform_function_override: Option<String>,
    // Field limits - Purpose: Bound sizes
    pub limits: ResourceLimits,
}
// Function analysis_loader_record takes an identifier, a kind, a location, a size, and digests and returns an artifact record - Purpose: Build records in one way
// Define a function called analysis_loader_record - Purpose: Fill every record field
pub fn analysis_loader_record(identifier: &str, kind: &str, location: &str, size: u64, byte_digest: &str, graph_digest: &str) -> ArtifactRecord {
    // Return the record - Purpose: Hand it to the caller
    ArtifactRecord { artifact_identifier: identifier.to_string(), artifact_kind: kind.to_string(), location: location.to_string(), size_in_bytes: size, byte_digest: byte_digest.to_string(), graph_digest: graph_digest.to_string(), digest_algorithm: "sha256".to_string() }
}
// Function analysis_loader_read_artifact takes an adapter, an entry, the scope, and limits and returns the loaded artifact - Purpose: Read one artifact by its kind
// Define a function called analysis_loader_read_artifact - Purpose: Dispatch to the right reader
pub fn analysis_loader_read_artifact(adapter: &dyn StorageAdapter, entry: &ManifestArtifact, scope: &str, limits: &ResourceLimits) -> Outcome<LoadedArtifact> {
    // Take the location to read - Purpose: Read it
    let location = entry.resolved_location.as_str();
    // Refuse cloud forms that have no adapter - Purpose: Fail closed, never pass on an unread location
    storage_adapter_choose_adapter(location)?;
    // Match block: graph artifacts are parsed and plain files are only digested - Purpose: Choose the reader by kind
    // Select by kind - Purpose: Pick the reader
    let summary: Option<ModelSummary> = match entry.artifact_kind.as_str() {
        // Read a SavedModel with the transform scope - Purpose: Find the embedded transform
        "saved_model" => Some(saved_model_reader_read_saved_model(adapter, location, Some(scope), limits)?),
        // Read a transform export - Purpose: Find its digest
        "transform_function" => Some(transform_function_reader_read_transform_function(adapter, location, limits)?),
        // Read an ONNX model with the transform scope - Purpose: Find the embedded transform
        "onnx_model" => Some(onnx_model_reader_read_onnx_model(adapter, location, Some(scope), limits)?),
        // Read a declaration - Purpose: Use the declared digest
        "artifact_declaration" => Some(artifact_declaration_reader_read_declaration(adapter, location, scope)?),
        // Plain files have no graph - Purpose: Only digest them
        _ => None,
    };
    // Conditional block: graph artifacts carry their own digests and sizes - Purpose: Fill the record from the summary
    // Check that a summary exists - Purpose: Use its digests
    if let Some(found) = &summary {
        // Build the record - Purpose: Report the artifact
        let record = analysis_loader_record(&entry.artifact_identifier, &entry.artifact_kind, &entry.location, found.size_in_bytes, &found.byte_digest, &found.graph_digest);
        // Return the loaded artifact - Purpose: Hand it to the caller
        return Ok(LoadedArtifact { identifier: entry.artifact_identifier.clone(), kind: entry.artifact_kind.clone(), written_location: entry.location.clone(), expected_digest: entry.expected_digest.clone(), present: true, summary, record });
    }
    // Check that the plain file exists - Purpose: A missing vocabulary is a finding, not a crash
    let present = adapter.check_exists(location);
    // Digest the file or leave blank - Purpose: Fill the record
    let (digest, size) = if present { storage_adapter_digest_location(adapter, location)? } else { (String::new(), 0) };
    // Return the loaded artifact - Purpose: Hand it to the caller
    Ok(LoadedArtifact { identifier: entry.artifact_identifier.clone(), kind: entry.artifact_kind.clone(), written_location: entry.location.clone(), expected_digest: entry.expected_digest.clone(), present, summary: None, record: analysis_loader_record(&entry.artifact_identifier, &entry.artifact_kind, &entry.location, size, &digest, "") })
}
// Function analysis_loader_load takes an adapter and a request and returns the full analysis - Purpose: The public entry that reads the contract, the manifest, and every artifact
// Define a function called analysis_loader_load - Purpose: Load everything
pub fn analysis_loader_load(adapter: &dyn StorageAdapter, request: &LoaderRequest) -> Outcome<BoundaryAnalysis> {
    // Load the contract - Purpose: Know the promise
    let contract = boundary_contract_load_contract(adapter, &request.contract_location)?;
    // Load the manifest - Purpose: Know what is deployed
    let manifest = runtime_manifest_reader_read_manifest(adapter, &request.manifest_location)?;
    // Choose the training location, honouring the override - Purpose: Support the command line override
    let training_written = request.transform_function_override.clone().unwrap_or_else(|| contract.required_artifact_location.clone());
    // Resolve the location against the contract unless overridden - Purpose: Read the right folder
    let training_resolved = if request.transform_function_override.is_some() { training_written.clone() } else { storage_adapter_resolve(&request.contract_location, &training_written) };
    // Describe the training artifact as a manifest entry - Purpose: Reuse the artifact reader
    let training_entry = ManifestArtifact { artifact_identifier: "training_transform".to_string(), artifact_kind: "transform_function".to_string(), location: training_written, resolved_location: training_resolved, expected_digest: String::new() };
    // Read the training transform - Purpose: Learn its digest
    let training = analysis_loader_read_artifact(adapter, &training_entry, &contract.transform_scope_name, &request.limits)?;
    // Copy the manifest artifacts - Purpose: Apply the override to the copy
    let mut entries: Vec<ManifestArtifact> = manifest.artifacts.clone();
    // Conditional block: a saved model override replaces every serving model entry - Purpose: Support the command line override
    // Check for the override - Purpose: Apply it
    if let Some(location) = &request.saved_model_override {
        // Drop existing model entries - Purpose: Replace them
        entries.retain(|entry| entry.artifact_kind != "saved_model" && entry.artifact_kind != "onnx_model" && entry.artifact_kind != "artifact_declaration");
        // Add the override entry - Purpose: Judge the given model
        entries.push(ManifestArtifact { artifact_identifier: "saved_model_override".to_string(), artifact_kind: "saved_model".to_string(), location: location.clone(), resolved_location: location.clone(), expected_digest: String::new() });
    }
    // Sort entries by identifier - Purpose: Keep output deterministic
    entries.sort_by(|left, right| left.artifact_identifier.cmp(&right.artifact_identifier));
    // Create an empty list - Purpose: Collect the loaded artifacts
    let mut artifacts: Vec<LoadedArtifact> = Vec::new();
    // Loop block: read each manifest artifact - Purpose: Gather the evidence
    // For each entry - Purpose: Read it
    for entry in &entries {
        // Read and add the artifact - Purpose: Collect it
        artifacts.push(analysis_loader_read_artifact(adapter, entry, &contract.transform_scope_name, &request.limits)?);
    }
    // Loop block: for each graph artifact, recognise an unscoped transform - Purpose: ONNX exports often name no scope
    for artifact in &mut artifacts {
        // Compare when both graphs were read - Purpose: Mark the steps that equal the training steps
        if let (Some(trained), Some(served)) = (training.summary.as_ref(), artifact.summary.as_mut()) { embedded_transform_matcher_mark(trained, served, &contract.transform_scope_name, &request.limits)?; }
    }
    // Choose the contract digest or the computed one - Purpose: Know what serving must match
    let training_digest = if contract.required_artifact_digest.is_empty() { training.summary.as_ref().and_then(|found| found.transform_digest.clone()).unwrap_or_default() } else { contract.required_artifact_digest.clone() };
    // Return the analysis - Purpose: Hand it to the gates
    Ok(BoundaryAnalysis { contract, runtime: manifest.runtime, training, training_digest, artifacts })
}

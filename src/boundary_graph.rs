// Module boundary_graph: builds the graph of nodes and edges for a boundary - Purpose: Hide how nodes and edges are stored so that every fault belongs to exactly one edge
// Import the analysis types - Purpose: Build the graph from loaded evidence
use crate::analysis_loader::{analysis_loader_read_artifact, BoundaryAnalysis, LoadedArtifact};
// Import the data model records - Purpose: Build the graph records
use crate::boundary_types::{ArtifactRecord, BoundaryEdge, BoundaryGraph, BoundaryNode, BoundaryViolation, SignatureDescription, TransformSummary};
// Import the result type - Purpose: Return failures in the shared form
use crate::error_model::Outcome;
// Import the model helpers - Purpose: Count transform operations and read signatures
use crate::model_summary::{model_summary_in_scope, SignatureSummary};
// Import the limits type - Purpose: Bound sizes during inspection
use crate::resource_limits::ResourceLimits;
// Import the manifest entry type - Purpose: Reuse the artifact reader for inspection
use crate::runtime_manifest_reader::ManifestArtifact;
// Import the catalog scan - Purpose: List statistic operations per artifact
use crate::statistic_operation_catalog::statistic_operation_catalog_scan;
// Import the storage interface - Purpose: Read artifacts during inspection
use crate::storage_adapter::StorageAdapter;
// Function boundary_graph_edge_training takes an artifact identifier and returns the identifier of its training_to_artifact edge - Purpose: Name edges in one way everywhere
// Return the edge name - Purpose: Let gates point at the edge
pub fn boundary_graph_edge_training(artifact_identifier: &str) -> String { format!("training_to_artifact:{}", artifact_identifier) }
// Function boundary_graph_edge_artifact takes an artifact identifier and returns the identifier of its artifact_to_serving edge - Purpose: Name edges in one way everywhere
// Return the edge name - Purpose: Let gates point at the edge
pub fn boundary_graph_edge_artifact(artifact_identifier: &str) -> String { format!("artifact_to_serving:{}", artifact_identifier) }
// Function boundary_graph_edge_signature takes a signature name and returns the identifier of its signature_to_model edge - Purpose: Name edges in one way everywhere
// Return the edge name - Purpose: Let gates point at the edge
pub fn boundary_graph_edge_signature(signature_name: &str) -> String { format!("signature_to_model:{}", signature_name) }
// Function boundary_graph_edge_client takes a declaration or signature name and returns the identifier of its client_to_signature edge - Purpose: Name edges in one way everywhere
// Return the edge name - Purpose: Let gates point at the edge
pub fn boundary_graph_edge_client(name: &str) -> String { format!("client_to_signature:{}", name) }
// Function boundary_graph_serving_model takes an analysis and returns the artifact whose signatures are judged - Purpose: Find the model that serving loads
// Define a function called boundary_graph_serving_model - Purpose: Pick the first model artifact
pub fn boundary_graph_serving_model(analysis: &BoundaryAnalysis) -> Option<&LoadedArtifact> {
    // Return the first artifact that is a model and was read - Purpose: One serving model is judged per boundary
    analysis.artifacts.iter().find(|artifact| ["saved_model", "onnx_model", "artifact_declaration"].contains(&artifact.kind.as_str()) && artifact.summary.is_some())
}
// Function boundary_graph_selected_signatures takes an analysis and returns the signatures to judge - Purpose: Honour the contract's model_signature
// Define a function called boundary_graph_selected_signatures - Purpose: Filter the signatures
pub fn boundary_graph_selected_signatures(analysis: &BoundaryAnalysis) -> Vec<SignatureSummary> {
    // Take every signature of the serving model - Purpose: Start from all of them
    let all: Vec<SignatureSummary> = boundary_graph_serving_model(analysis).and_then(|model| model.summary.as_ref()).map(|summary| summary.signatures.clone()).unwrap_or_default();
    // Keep the named signature, or all when none is named - Purpose: Judge what the contract says
    all.into_iter().filter(|signature| analysis.contract.model_signature.is_empty() || signature.name == analysis.contract.model_signature).collect()
}
// Function boundary_graph_artifact_node takes a loaded artifact and returns its node - Purpose: Describe an artifact as a graph node
// Define a function called boundary_graph_artifact_node - Purpose: Build one node
fn boundary_graph_artifact_node(artifact: &LoadedArtifact, node_kind: &str, identifier: &str) -> BoundaryNode {
    // Return the node with its record and statistics - Purpose: Show what each artifact holds
    BoundaryNode { node_identifier: identifier.to_string(), node_kind: node_kind.to_string(), display_name: artifact.identifier.clone(), runtime: String::new(), attached_artifacts: vec![artifact.record.clone()], detected_statistic_operations: artifact.summary.as_ref().map(statistic_operation_catalog_scan).unwrap_or_default() }
}
// Function boundary_graph_transform_summary takes a loaded artifact and returns its transform summary when it has a graph - Purpose: Summarize the embedded transform
// Define a function called boundary_graph_transform_summary - Purpose: Build one summary
fn boundary_graph_transform_summary(artifact: &LoadedArtifact, scope: &str) -> Option<TransformSummary> {
    // Take the model summary - Purpose: Only graph artifacts have transforms
    let summary = artifact.summary.as_ref()?;
    // Count the transform operations - Purpose: Show how big the transform is
    let count = summary.operations.iter().filter(|operation| operation.op_type != "Placeholder" && (artifact.kind == "transform_function" || model_summary_in_scope(&operation.name, scope))).count();
    // Return the summary - Purpose: Hand it to the caller
    Some(TransformSummary { artifact_identifier: artifact.identifier.clone(), transform_digest: summary.transform_digest.clone().unwrap_or_default(), operation_count: count as u64 })
}
// Function boundary_graph_signature_descriptions takes signatures and returns their descriptions - Purpose: List signatures in the graph document
// Define a function called boundary_graph_signature_descriptions - Purpose: Convert signatures
fn boundary_graph_signature_descriptions(signatures: &[SignatureSummary]) -> Vec<SignatureDescription> {
    // Return the descriptions - Purpose: Hand them to the caller
    signatures.iter().map(|signature| SignatureDescription { signature_name: signature.name.clone(), input_names: signature.inputs.iter().map(|pair| pair.0.clone()).collect(), output_names: signature.outputs.iter().map(|pair| pair.0.clone()).collect() }).collect()
}
// Function boundary_graph_edge takes an identifier, endpoints, and a kind and returns an edge judged clean - Purpose: Build edges in one way
// Define a function called boundary_graph_edge - Purpose: Build one edge
fn boundary_graph_edge(identifier: String, source: &str, target: &str, kind: &str, verdict: &str) -> BoundaryEdge {
    // Return the edge - Purpose: Hand it to the caller
    BoundaryEdge { edge_identifier: identifier, source_node_identifier: source.to_string(), target_node_identifier: target.to_string(), edge_kind: kind.to_string(), edge_verdict: verdict.to_string() }
}
// Function boundary_graph_build_graph takes an analysis and returns the boundary graph with every edge clean - Purpose: Build the graph that the gates then judge
// Define a function called boundary_graph_build_graph - Purpose: Build nodes and edges
pub fn boundary_graph_build_graph(analysis: &BoundaryAnalysis) -> BoundaryGraph {
    // Take the scope name - Purpose: Summarize transforms
    let scope = analysis.contract.transform_scope_name.as_str();
    // Start with the training transform node - Purpose: The boundary begins at training
    let mut nodes: Vec<BoundaryNode> = vec![boundary_graph_artifact_node(&analysis.training, "training_transform", "training_transform")];
    // Create an empty edge list - Purpose: Collect edges
    let mut edges: Vec<BoundaryEdge> = Vec::new();
    // Start the transform summaries with training - Purpose: Show the training transform
    let mut summaries: Vec<TransformSummary> = boundary_graph_transform_summary(&analysis.training, scope).into_iter().collect();
    // Add the serving runtime node - Purpose: The boundary ends at serving
    nodes.push(BoundaryNode { node_identifier: "serving_runtime".to_string(), node_kind: "serving_runtime".to_string(), display_name: analysis.runtime.clone(), runtime: analysis.runtime.clone(), attached_artifacts: vec![], detected_statistic_operations: vec![] });
    // Loop block: add a node and edges for each attached artifact - Purpose: Show every handoff
    // For each artifact - Purpose: Add it
    for artifact in &analysis.artifacts {
        // Name the node - Purpose: Keep node names unique
        let node_identifier = format!("artifact:{}", artifact.identifier);
        // Add the node - Purpose: Show the artifact
        nodes.push(boundary_graph_artifact_node(artifact, "exported_artifact", &node_identifier));
        // Add the edge from the artifact to serving - Purpose: Show the handoff
        edges.push(boundary_graph_edge(boundary_graph_edge_artifact(&artifact.identifier), &node_identifier, "serving_runtime", "artifact_to_serving", "clean"));
        // Conditional block: transform carrying artifacts also receive an edge from training - Purpose: Show where the frozen transform came from
        // Check the kind - Purpose: Only graph artifacts carry transforms
        if ["saved_model", "transform_function", "onnx_model", "artifact_declaration"].contains(&artifact.kind.as_str()) {
            // Add the edge from training - Purpose: Show the handoff
            edges.push(boundary_graph_edge(boundary_graph_edge_training(&artifact.identifier), "training_transform", &node_identifier, "training_to_artifact", "clean"));
        }
        // Add the transform summary - Purpose: Show what each artifact holds
        summaries.extend(boundary_graph_transform_summary(artifact, scope));
    }
    // Take the judged signatures - Purpose: Add their nodes
    let signatures = boundary_graph_selected_signatures(analysis);
    // Loop block: add a node and an edge for each signature - Purpose: Show where requests enter the model
    // For each signature - Purpose: Add it
    for signature in &signatures {
        // Name the node - Purpose: Keep node names unique
        let node_identifier = format!("signature:{}", signature.name);
        // Add the signature node - Purpose: Show the entry point
        nodes.push(BoundaryNode { node_identifier: node_identifier.clone(), node_kind: "serving_signature".to_string(), display_name: signature.name.clone(), runtime: String::new(), attached_artifacts: vec![], detected_statistic_operations: vec![] });
        // Add the edge into the model - Purpose: Show the handoff
        edges.push(boundary_graph_edge(boundary_graph_edge_signature(&signature.name), &node_identifier, "serving_runtime", "signature_to_model", "clean"));
    }
    // Choose the signature that client transforms feed - Purpose: Give client edges a target
    let primary = signatures.first().map(|signature| format!("signature:{}", signature.name)).unwrap_or_else(|| "serving_runtime".to_string());
    // Loop block: add a node and an edge for each declared client transform - Purpose: Show split preprocessing
    // For each declaration - Purpose: Add it
    for declaration in &analysis.contract.client_transforms {
        // Name the node - Purpose: Keep node names unique
        let node_identifier = format!("client:{}", declaration.declaration_identifier);
        // Add the client node - Purpose: Show the declared step
        nodes.push(BoundaryNode { node_identifier: node_identifier.clone(), node_kind: "client_transform".to_string(), display_name: declaration.operation_name.clone(), runtime: String::new(), attached_artifacts: vec![], detected_statistic_operations: vec![] });
        // Add the edge into the signature - Purpose: Show the handoff
        edges.push(boundary_graph_edge(boundary_graph_edge_client(&declaration.declaration_identifier), &node_identifier, &primary, "client_to_signature", "clean"));
    }
    // Conditional block: pre-transformed serving receives its inputs from a client supplied node - Purpose: Give the client_to_signature fault an edge to point at
    // Check the stage - Purpose: Add the node only when needed
    if analysis.contract.expected_input_stage == "pre_transformed_tensors" {
        // Add the client inputs node - Purpose: Show where transformed inputs come from
        nodes.push(BoundaryNode { node_identifier: "client_inputs".to_string(), node_kind: "client_transform".to_string(), display_name: "client supplied inputs".to_string(), runtime: String::new(), attached_artifacts: vec![], detected_statistic_operations: vec![] });
        // Loop block: add one edge per signature - Purpose: Each signature receives the client inputs
        // For each signature - Purpose: Add its edge
        for signature in &signatures {
            // Add the edge - Purpose: Show the handoff
            edges.push(boundary_graph_edge(boundary_graph_edge_client(&signature.name), "client_inputs", &format!("signature:{}", signature.name), "client_to_signature", "clean"));
        }
    }
    // Sort nodes by identifier - Purpose: Keep output deterministic
    nodes.sort_by(|left, right| left.node_identifier.cmp(&right.node_identifier));
    // Sort edges by identifier - Purpose: Keep output deterministic
    edges.sort_by(|left, right| left.edge_identifier.cmp(&right.edge_identifier));
    // Return the graph - Purpose: Hand it to the caller
    BoundaryGraph { nodes, edges, signatures: boundary_graph_signature_descriptions(&signatures), transform_summaries: summaries }
}
// Function boundary_graph_apply_verdicts takes a graph, violations, and waived violations and sets each edge verdict - Purpose: Mark violated, waived, and undetermined edges
// Define a function called boundary_graph_apply_verdicts - Purpose: Set the edge verdicts
pub fn boundary_graph_apply_verdicts(graph: &mut BoundaryGraph, violations: &[BoundaryViolation], waived: &[BoundaryViolation]) {
    // Loop block: for each edge, decide its verdict from the violations that point at it - Purpose: Say which handoffs are broken
    // For each edge - Purpose: Decide its verdict
    for edge in graph.edges.iter_mut() {
        // Collect unwaived violations on the edge - Purpose: Know what is wrong here
        let own: Vec<&BoundaryViolation> = violations.iter().filter(|violation| violation.edge_reference == edge.edge_identifier).collect();
        // Conditional block: pick the strongest verdict - Purpose: Violated beats undetermined, which beats waived, which beats clean
        // Set the verdict - Purpose: Show the result on the picture
        edge.edge_verdict = if own.iter().any(|violation| violation.evidence_confidence != "undetermined") { "violated" } else if !own.is_empty() { "undetermined" } else if waived.iter().any(|violation| violation.edge_reference == edge.edge_identifier) { "waived" } else { "clean" }.to_string();
    }
}
// Function boundary_graph_inspect_artifacts takes an adapter, kind and location pairs, a scope, and limits and returns a graph and records - Purpose: Report what is on the boundary without judging it
// Define a function called boundary_graph_inspect_artifacts - Purpose: Build the inspection graph
pub fn boundary_graph_inspect_artifacts(adapter: &dyn StorageAdapter, items: &[(String, String)], scope: &str, limits: &ResourceLimits) -> Outcome<(BoundaryGraph, Vec<ArtifactRecord>)> {
    // Create an empty graph - Purpose: Fill it per artifact
    let mut graph = BoundaryGraph { nodes: vec![], edges: vec![], signatures: vec![], transform_summaries: vec![] };
    // Create an empty record list - Purpose: Collect the artifact records
    let mut records: Vec<ArtifactRecord> = Vec::new();
    // Loop block: read each artifact and add its node, signatures, and edges - Purpose: List everything found
    // For each artifact - Purpose: Read it
    for (kind, location) in items {
        // Describe the artifact - Purpose: Reuse the artifact reader
        let entry = ManifestArtifact { artifact_identifier: kind.clone(), artifact_kind: kind.clone(), location: location.clone(), resolved_location: location.clone(), expected_digest: String::new() };
        // Read it - Purpose: Learn what it holds
        let artifact = analysis_loader_read_artifact(adapter, &entry, scope, limits)?;
        // Name the node - Purpose: Keep node names unique
        let node_identifier = format!("artifact:{}", kind);
        // Add the node - Purpose: Show the artifact
        graph.nodes.push(boundary_graph_artifact_node(&artifact, "exported_artifact", &node_identifier));
        // Add its transform summary - Purpose: Show the embedded transform
        graph.transform_summaries.extend(boundary_graph_transform_summary(&artifact, scope));
        // Take its signatures - Purpose: List them
        let signatures = artifact.summary.as_ref().map(|summary| summary.signatures.clone()).unwrap_or_default();
        // Add their descriptions - Purpose: Show the inputs and outputs
        graph.signatures.extend(boundary_graph_signature_descriptions(&signatures));
        // Loop block: add a signature node and an edge for each signature - Purpose: Show how requests enter this artifact
        // For each signature - Purpose: Add it
        for signature in &signatures {
            // Name the node - Purpose: Keep node names unique
            let signature_node = format!("signature:{}:{}", kind, signature.name);
            // Add the signature node - Purpose: Show the entry point
            graph.nodes.push(BoundaryNode { node_identifier: signature_node.clone(), node_kind: "serving_signature".to_string(), display_name: signature.name.clone(), runtime: String::new(), attached_artifacts: vec![], detected_statistic_operations: vec![] });
            // Add an edge that is not judged - Purpose: Inspection never judges
            graph.edges.push(boundary_graph_edge(format!("artifact_to_serving:{}:{}", kind, signature.name), &node_identifier, &signature_node, "artifact_to_serving", "undetermined"));
        }
        // Add the record - Purpose: Report the artifact
        records.push(artifact.record);
    }
    // Sort nodes - Purpose: Keep output deterministic
    graph.nodes.sort_by(|left, right| left.node_identifier.cmp(&right.node_identifier));
    // Sort edges - Purpose: Keep output deterministic
    graph.edges.sort_by(|left, right| left.edge_identifier.cmp(&right.edge_identifier));
    // Return the graph and records - Purpose: Hand them to the caller
    Ok((graph, records))
}

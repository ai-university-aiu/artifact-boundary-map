// Module dot_writer: writes a boundary graph as DOT text - Purpose: Give free graph programs a plain-text picture source
// Import the graph record - Purpose: Read nodes and edges
use crate::boundary_types::BoundaryGraph;
// Function dot_writer_quote takes text and returns it quoted for DOT - Purpose: Keep odd characters from breaking the output
// Define a function called dot_writer_quote - Purpose: Quote one string
fn dot_writer_quote(text: &str) -> String {
    // Return the text in double quotes with escapes - Purpose: Produce valid DOT
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n"))
}
// Function dot_writer_edge_style takes a verdict and returns the DOT line style - Purpose: Mark violated edges by style as well as by label
// Define a function called dot_writer_edge_style - Purpose: Choose a style per verdict
pub fn dot_writer_edge_style(verdict: &str) -> &'static str {
    // Match block: choose by verdict - Purpose: Use a different style for each state
    // Select by verdict - Purpose: Choose the style
    match verdict {
        // Clean edges are solid - Purpose: The normal look
        "clean" => "solid",
        // Violated edges are dashed - Purpose: Stand out without relying on colour
        "violated" => "dashed",
        // Waived edges are bold - Purpose: Show an accepted exception
        "waived" => "bold",
        // Undetermined edges are dotted - Purpose: Show that the tool could not tell
        _ => "dotted",
    }
}
// Function dot_writer_write_dot takes a graph and returns DOT text - Purpose: The public entry for DOT output
// Define a function called dot_writer_write_dot - Purpose: Write the whole graph
pub fn dot_writer_write_dot(graph: &BoundaryGraph) -> String {
    // Start the graph text - Purpose: Lay the graph out left to right
    let mut text = String::from("digraph boundary {\n  rankdir=LR;\n");
    // Loop block: write one box per node - Purpose: Show every part of the boundary
    // For each node - Purpose: Write it
    for node in &graph.nodes {
        // Write the node line - Purpose: Show its name and kind
        text.push_str(&format!("  {} [shape=box, label={}];\n", dot_writer_quote(&node.node_identifier), dot_writer_quote(&format!("{}\n{}", node.display_name, node.node_kind))));
    }
    // Loop block: write one line per edge, labelled with its verdict - Purpose: Show every handoff and whether it is clean
    // For each edge - Purpose: Write it
    for edge in &graph.edges {
        // Write the edge line - Purpose: Label the verdict in text so colour is not needed
        text.push_str(&format!("  {} -> {} [style={}, label={}];\n", dot_writer_quote(&edge.source_node_identifier), dot_writer_quote(&edge.target_node_identifier), dot_writer_edge_style(&edge.edge_verdict), dot_writer_quote(&format!("{}: {}", edge.edge_identifier, edge.edge_verdict))));
    }
    // Close the graph - Purpose: Finish valid DOT
    text.push_str("}\n");
    // Return the text - Purpose: Hand it to the caller
    text
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the render test group for DOT
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Import the record types - Purpose: Build a graph
    use crate::boundary_types::{BoundaryEdge, BoundaryNode};
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called violated_edges_carry_a_label_as_well_as_a_style - Purpose: Check the accessibility rule
    fn violated_edges_carry_a_label_as_well_as_a_style() {
        // Define a node helper - Purpose: Keep the test short
        let node = |identifier: &str| BoundaryNode { node_identifier: identifier.to_string(), node_kind: "serving_signature".to_string(), display_name: identifier.to_string(), runtime: String::new(), attached_artifacts: vec![], detected_statistic_operations: vec![] };
        // Build a graph with one violated edge - Purpose: Provide input
        let graph = BoundaryGraph { nodes: vec![node("a"), node("b")], edges: vec![BoundaryEdge { edge_identifier: "e".to_string(), source_node_identifier: "a".to_string(), target_node_identifier: "b".to_string(), edge_kind: "signature_to_model".to_string(), edge_verdict: "violated".to_string() }], signatures: vec![], transform_summaries: vec![] };
        // Write the DOT text - Purpose: Run the code under test
        let text = dot_writer_write_dot(&graph);
        // Assert both the style and the label - Purpose: Check the rule
        assert!(text.contains("style=dashed") && text.contains("label=\"e: violated\""));
    }
}

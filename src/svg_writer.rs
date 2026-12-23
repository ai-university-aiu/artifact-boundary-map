// Module svg_writer: draws a boundary graph as an SVG picture with its own layered layout - Purpose: Need no outside drawing program
// Import the graph record - Purpose: Read nodes and edges
use crate::boundary_types::BoundaryGraph;
// Import the ordered map - Purpose: Keep node positions in order
use std::collections::BTreeMap;
// Function svg_writer_escape takes text and returns it safe for XML - Purpose: Keep node names from breaking the picture
// Define a function called svg_writer_escape - Purpose: Escape one string
fn svg_writer_escape(text: &str) -> String {
    // Return the text with the four special characters replaced - Purpose: Produce valid XML
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
// Function svg_writer_layer takes a node kind and returns its column - Purpose: Place training on the left and serving on the right
// Define a function called svg_writer_layer - Purpose: Choose a column
fn svg_writer_layer(node_kind: &str) -> usize {
    // Match block: choose by kind - Purpose: Follow the direction of the handoff
    // Select by kind - Purpose: Choose the column
    match node_kind {
        // Sources of transforms - Purpose: Leftmost column
        "training_transform" | "client_transform" => 0,
        // Saved artifacts - Purpose: Second column
        "exported_artifact" => 1,
        // Signatures - Purpose: Third column
        "serving_signature" => 2,
        // The serving runtime - Purpose: Rightmost column
        _ => 3,
    }
}
// Function svg_writer_write_svg takes a graph and returns SVG text - Purpose: The public entry for SVG output
// Define a function called svg_writer_write_svg - Purpose: Write the whole picture
pub fn svg_writer_write_svg(graph: &BoundaryGraph) -> String {
    // Create an empty position map - Purpose: Remember where each box sits
    let mut positions: BTreeMap<String, (i64, i64)> = BTreeMap::new();
    // Create a row counter per column - Purpose: Stack boxes within a column
    let mut rows = [0i64; 4];
    // Loop block: place each node in its column at the next free row - Purpose: Lay the graph out in layers
    // For each node - Purpose: Place it
    for node in &graph.nodes {
        // Choose the column - Purpose: Find the x position
        let layer = svg_writer_layer(&node.node_kind);
        // Store the top left corner - Purpose: Know where to draw lines
        positions.insert(node.node_identifier.clone(), (20 + layer as i64 * 260, 20 + rows[layer] * 70));
        // Move to the next row - Purpose: Stack boxes
        rows[layer] += 1;
    }
    // Compute the picture height - Purpose: Fit every row
    let height = 40 + rows.iter().max().copied().unwrap_or(0) * 70;
    // Start the picture with an arrow head definition - Purpose: Show the direction of each handoff
    let mut text = format!("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"1060\" height=\"{}\" font-family=\"sans-serif\" font-size=\"12\">\n<defs><marker id=\"arrow\" markerWidth=\"10\" markerHeight=\"10\" refX=\"9\" refY=\"3\" orient=\"auto\"><path d=\"M0,0 L0,6 L9,3 z\" fill=\"#333\"/></marker></defs>\n", height);
    // Loop block: draw each edge with a line style and a text label - Purpose: Show every handoff and its verdict without relying on colour
    // For each edge - Purpose: Draw it
    for edge in &graph.edges {
        // Find both ends or skip the edge - Purpose: Draw only edges whose nodes exist
        let (Some(source), Some(target)) = (positions.get(&edge.source_node_identifier), positions.get(&edge.target_node_identifier)) else { continue };
        // Choose a dashed line for anything not clean - Purpose: Mark faults by style
        let dash = if edge.edge_verdict == "clean" { "" } else { " stroke-dasharray=\"6 4\"" };
        // Choose a colour - Purpose: Add colour as a second cue only
        let colour = if edge.edge_verdict == "violated" { "#c0392b" } else { "#333333" };
        // Compute the line ends - Purpose: Join the right side of one box to the left side of the next
        let (x1, y1, x2, y2) = (source.0 + 200, source.1 + 22, target.0, target.1 + 22);
        // Write the line - Purpose: Draw the handoff
        text.push_str(&format!("<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{}\" stroke-width=\"2\"{} marker-end=\"url(#arrow)\"/>\n", x1, y1, x2, y2, colour, dash));
        // Write the verdict label at the middle - Purpose: Say clean or violated in words
        text.push_str(&format!("<text x=\"{}\" y=\"{}\" fill=\"{}\">{}</text>\n", (x1 + x2) / 2 - 20, (y1 + y2) / 2 - 4, colour, svg_writer_escape(&edge.edge_verdict)));
    }
    // Loop block: draw each node as a box with its name and kind - Purpose: Show every part of the boundary
    // For each node - Purpose: Draw it
    for node in &graph.nodes {
        // Take the corner - Purpose: Position the box
        let (x, y) = positions[&node.node_identifier];
        // Write the box and its two lines of text - Purpose: Name each part
        text.push_str(&format!("<rect x=\"{}\" y=\"{}\" width=\"200\" height=\"44\" fill=\"#f4f6f8\" stroke=\"#333333\"/>\n<text x=\"{}\" y=\"{}\">{}</text>\n<text x=\"{}\" y=\"{}\" fill=\"#666666\">{}</text>\n", x, y, x + 8, y + 18, svg_writer_escape(&node.display_name), x + 8, y + 34, svg_writer_escape(&node.node_kind)));
    }
    // Close the picture - Purpose: Finish valid SVG
    text.push_str("</svg>\n");
    // Return the text - Purpose: Hand it to the caller
    text
}

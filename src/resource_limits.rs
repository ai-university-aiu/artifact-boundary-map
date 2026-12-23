// Module resource_limits: the numbers that bound memory and graph size - Purpose: Stop hostile or oversized files from exhausting the machine
// Derive debug printing and copying - Purpose: Let limits be passed by value into every reader
#[derive(Debug, Clone, Copy)]
// Define a structure called ResourceLimits - Purpose: Group every safety limit in one record
pub struct ResourceLimits {
    // Field maximum_graph_bytes - Purpose: Refuse graph files larger than this many bytes
    pub maximum_graph_bytes: u64,
    // Field maximum_node_count - Purpose: Refuse graphs with more operations than this
    pub maximum_node_count: usize,
    // Field maximum_depth - Purpose: Refuse graphs whose dependency chains are deeper than this
    pub maximum_depth: usize,
}
// Function resource_limits_default returns the default limits - Purpose: Give every command the documented defaults of 512 megabytes and one million nodes
// Define a function called resource_limits_default - Purpose: Provide the default limits
pub fn resource_limits_default() -> ResourceLimits {
    // Return limits of 512 megabytes, one million nodes, and depth 5000 - Purpose: Match the Specification default
    ResourceLimits { maximum_graph_bytes: 512 * 1024 * 1024, maximum_node_count: 1_000_000, maximum_depth: 5000 }
}

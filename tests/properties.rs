// Integration test properties: property tests of the canonical forms and the decoders - Purpose: Check the invariants that example tests can only sample
// Import the document parser - Purpose: Read YAML in two orders
use artifact_boundary_map::boundary_contract::boundary_contract_parse_text;
// Import the date functions - Purpose: Check the round trip
use artifact_boundary_map::clock::{clock_format_instant, clock_parse_instant};
// Import the varint encoder - Purpose: Check the decoder against it
use artifact_boundary_map::fixture_encoder::fixture_encoder_varint;
// Import the graph digest - Purpose: Check canonical form
use artifact_boundary_map::graph_digest::graph_digest_transform;
// Import the operation type - Purpose: Build random graphs
use artifact_boundary_map::model_summary::GraphOperation;
// Import the decoders - Purpose: Feed them random bytes
use artifact_boundary_map::protocol_buffer_reader::{protocol_buffer_reader_packed_varints, protocol_buffer_reader_parse_fields};
// Import the default limits - Purpose: Provide limits
use artifact_boundary_map::resource_limits::resource_limits_default;
// Import the parameter digest - Purpose: Check order independence
use artifact_boundary_map::split_preprocessing::split_preprocessing_parameter_digest;
// Import the property testing tools - Purpose: Generate random inputs
use proptest::prelude::*;
// Import the ordered map - Purpose: Build attributes
use std::collections::BTreeMap;
// Function build_graph takes a plan of operation kinds and input choices and returns a graph with the given names - Purpose: Make random acyclic graphs
// Define a function called build_graph - Purpose: Turn a plan into operations
fn build_graph(plan: &[(u8, Vec<usize>)], names: &[String]) -> Vec<GraphOperation> {
    // Return operations whose inputs point only at earlier ones - Purpose: Keep the graph acyclic
    plan.iter().enumerate().map(|(index, (kind, choices))| GraphOperation { name: names[index].clone(), op_type: format!("Kind{}", kind), inputs: if index == 0 { vec![] } else { choices.iter().map(|choice| names[choice % index].clone()).collect() }, attributes: BTreeMap::new() }).collect()
}
// Begin a block of property tests - Purpose: Run each property on many random inputs
proptest! {
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random graphs - Purpose: Equivalent exports must share a digest
    fn graph_digest_ignores_node_order_and_node_names(plan in proptest::collection::vec((0u8..4, proptest::collection::vec(0usize..100, 0..3)), 1..12), seed in 0u64..1000) {
        // Name the nodes one way - Purpose: Provide the first export
        let names: Vec<String> = (0..plan.len()).map(|index| format!("node_{}", index)).collect();
        // Name the nodes another way - Purpose: Provide the equivalent export
        let renamed: Vec<String> = (0..plan.len()).map(|index| format!("other_{}_{}", seed, index * 7)).collect();
        // Build the first graph - Purpose: Provide input
        let first = build_graph(&plan, &names);
        // Build the renamed graph - Purpose: Provide input
        let mut second = build_graph(&plan, &renamed);
        // Reverse the node order - Purpose: Change the order as well as the names
        second.reverse();
        // Take the default limits - Purpose: Provide limits
        let limits = resource_limits_default();
        // Assert equal digests - Purpose: The canonical form property
        prop_assert_eq!(graph_digest_transform(&first, &[], None, &limits).unwrap(), graph_digest_transform(&second, &[], None, &limits).unwrap());
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random settings - Purpose: Equal settings in any order give one digest
    fn parameter_digest_ignores_the_order_in_which_settings_are_written(pairs in proptest::collection::btree_map("[a-z]{1,8}", 0i64..1000, 1..8)) {
        // Write the settings in sorted order - Purpose: Provide the first YAML
        let forward: String = pairs.iter().map(|(key, value)| format!("{}: {}\n", key, value)).collect();
        // Write the settings in reverse order - Purpose: Provide the second YAML
        let backward: String = pairs.iter().rev().map(|(key, value)| format!("{}: {}\n", key, value)).collect();
        // Define a digest helper - Purpose: Keep the assertion short
        let digest = |text: &str| split_preprocessing_parameter_digest(&serde_json::from_value(boundary_contract_parse_text(text).unwrap()).unwrap());
        // Assert equal digests - Purpose: The order independence property
        prop_assert_eq!(digest(&forward), digest(&backward));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random instants - Purpose: Parsing must undo formatting
    fn dates_survive_a_round_trip(seconds in 0i64..4_102_444_800) {
        // Assert the round trip - Purpose: The date arithmetic property
        prop_assert_eq!(clock_parse_instant(&clock_format_instant(seconds)), Some(seconds));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random bytes - Purpose: Hostile input must never crash the reader
    fn the_decoders_never_panic_on_random_bytes(bytes in proptest::collection::vec(any::<u8>(), 0..300)) {
        // Decode as a message - Purpose: Only a result is allowed, never a panic
        let _ = protocol_buffer_reader_parse_fields(&bytes, "random");
        // Decode as packed numbers - Purpose: Only a result is allowed, never a panic
        let _ = protocol_buffer_reader_packed_varints(&bytes, "random");
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a property over random numbers - Purpose: The decoder must invert the encoder
    fn encoded_numbers_decode_to_themselves(number in any::<u64>()) {
        // Decode the encoded number - Purpose: Get it back
        let decoded = protocol_buffer_reader_packed_varints(&fixture_encoder_varint(number), "memory").unwrap();
        // Assert the same number - Purpose: The round trip property
        prop_assert_eq!(decoded, vec![number as i64]);
    }
}

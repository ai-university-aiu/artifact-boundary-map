// Example generate_conformance_fixtures: writes the exports used by the conformance suite - Purpose: Make the seeded-fault fixtures reproducible from code instead of keeping unexplained binary files
// Import the TensorFlow fixture builders - Purpose: Build the exports
use artifact_boundary_map::fixture_builder::{fixture_builder_serving_bytes, fixture_builder_training_bytes, fixture_builder_write_export};
// Import the ONNX fixture builders - Purpose: Build the ONNX exports
use artifact_boundary_map::fixture_onnx_builder::{fixture_onnx_builder_serving_bytes, fixture_onnx_builder_training_bytes};
// Import the file system module - Purpose: Write the files
use std::fs;
// Import the Path type - Purpose: Name the folders
use std::path::Path;
// Define the main function - Purpose: Start the generator
fn main() {
    // Take the target folder from the first argument - Purpose: Allow a different place for experiments
    let root = std::env::args().nth(1).unwrap_or_else(|| "tests/conformance".to_string());
    // Turn the text into a path - Purpose: Join folder names
    let root = Path::new(&root);
    // Loop block: write each serving export, noting whether its vocabulary ships - Purpose: Create every seeded fault export
    // For each export description - Purpose: Write it
    for (folder, variant, vocabulary) in [("clean_export", "clean", true), ("bypass_export", "bypass", true), ("partial_bypass_export", "partial_bypass", true), ("batch_mean_export", "batch_mean", true), ("missing_vocabulary_export", "clean", false), ("wrong_version_export", "wrong_version", true), ("state_policy_export", "state_policy", true), ("unparseable_export", "unparseable", true)] {
        // Write the export folder - Purpose: Provide the input
        fixture_builder_write_export(&root.join("exports").join(folder), &fixture_builder_serving_bytes(variant), vocabulary);
    }
    // Loop block: write each training transform export with its metadata - Purpose: Provide the frozen transforms that training saved
    // For each training export description - Purpose: Write it
    for (folder, variant) in [("training_clean", "clean"), ("training_batch_mean", "batch_mean"), ("training_unparseable", "unparseable")] {
        // Name the export root - Purpose: Follow the tf.transform layout
        let base = root.join("training").join(folder);
        // Write the transform function folder - Purpose: Provide the graph and the assets
        fixture_builder_write_export(&base.join("transform_fn"), &fixture_builder_training_bytes(variant), true);
        // Create the metadata folder - Purpose: Follow the tf.transform layout
        fs::create_dir_all(base.join("transformed_metadata")).unwrap();
        // Write the metadata naming the transformed columns - Purpose: Exercise the metadata reader
        fs::write(base.join("transformed_metadata/schema.pbtxt"), "feature {\n  name: \"age_scaled\"\n}\nfeature {\n  name: \"plan_index\"\n}\nfeature {\n  name: \"spend_scaled\"\n}\n").unwrap();
    }
    // Build a clean model - Purpose: Cut it short for the hostile file case
    let truncated = fixture_builder_serving_bytes("clean");
    // Write half of the model file - Purpose: Provide a truncated file
    fixture_builder_write_export(&root.join("exports/truncated_export"), &truncated[..truncated.len() / 2], true);
    // Create the ONNX folder - Purpose: Hold the ONNX files
    fs::create_dir_all(root.join("onnx")).unwrap();
    // Write the clean ONNX model - Purpose: Provide the clean input
    fs::write(root.join("onnx/onnx_clean.onnx"), fixture_onnx_builder_serving_bytes("clean")).unwrap();
    // Write the bypass ONNX model - Purpose: Provide the faulty input
    fs::write(root.join("onnx/onnx_bypass.onnx"), fixture_onnx_builder_serving_bytes("bypass")).unwrap();
    // Write the partial bypass ONNX model - Purpose: Provide the input that goes around the transform
    fs::write(root.join("onnx/onnx_partial_bypass.onnx"), fixture_onnx_builder_serving_bytes("partial_bypass")).unwrap();
    // Write the ONNX training transform - Purpose: Provide the frozen transform
    fs::write(root.join("onnx/training_transform.onnx"), fixture_onnx_builder_training_bytes()).unwrap();
}

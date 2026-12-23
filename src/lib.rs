// Library root: declares every module and holds no logic - Purpose: Keep the structure of the crate visible in one place
// Declare the analysis_loader module - Purpose: Read all artifacts
pub mod analysis_loader;
// Declare the artifact_declaration_reader module - Purpose: Read declared pipelines
pub mod artifact_declaration_reader;
// Declare the artifact_version_pinning module - Purpose: Compare transform versions
pub mod artifact_version_pinning;
// Declare the boundary_contract module - Purpose: Load the contract
pub mod boundary_contract;
// Declare the boundary_graph module - Purpose: Build the graph
pub mod boundary_graph;
// Declare the boundary_report module - Purpose: Assemble the report
pub mod boundary_report;
// Declare the boundary_types module - Purpose: Hold the data model
pub mod boundary_types;
// Declare the clock module - Purpose: Hide the system time
pub mod clock;
// Declare the command_line module - Purpose: Parse arguments
pub mod command_line;
// Declare the content_digest module - Purpose: Make digests
pub mod content_digest;
// Declare the dot_writer module - Purpose: Write DOT
pub mod dot_writer;
// Declare the error_model module - Purpose: Hold the failure table
pub mod error_model;
// Declare the fixture_builder module - Purpose: Build test fixtures
pub mod fixture_builder;
// Declare the fixture_encoder module - Purpose: Encode protocol buffers for fixtures
pub mod fixture_encoder;
// Declare the fixture_onnx_builder module - Purpose: Build ONNX test fixtures
pub mod fixture_onnx_builder;
// Declare the freeze_verification module - Purpose: Find unfrozen statistics
pub mod freeze_verification;
// Declare the graph_digest module - Purpose: Digest graphs canonically
pub mod graph_digest;
// Declare the initialize_contract_command module - Purpose: Write draft contracts
pub mod initialize_contract_command;
// Declare the inspect_command module - Purpose: Inspect artifacts
pub mod inspect_command;
// Declare the local_folder_adapter module - Purpose: Read local paths
pub mod local_folder_adapter;
// Declare the model_assembler module - Purpose: Finish model summaries
pub mod model_assembler;
// Declare the model_summary module - Purpose: Describe models
pub mod model_summary;
// Declare the onnx_model_reader module - Purpose: Read ONNX models
pub mod onnx_model_reader;
// Declare the print_schema_command module - Purpose: Print schemas
pub mod print_schema_command;
// Declare the protocol_buffer_reader module - Purpose: Decode protocol buffers
pub mod protocol_buffer_reader;
// Declare the raw_bypass_detection module - Purpose: Find raw bypasses
pub mod raw_bypass_detection;
// Declare the render_command module - Purpose: Draw pictures
pub mod render_command;
// Declare the resource_limits module - Purpose: Bound resources
pub mod resource_limits;
// Declare the rest_interface module - Purpose: Hold the serve command
pub mod rest_interface;
// Declare the runtime_manifest_reader module - Purpose: Read manifests
pub mod runtime_manifest_reader;
// Declare the sarif_writer module - Purpose: Write SARIF
pub mod sarif_writer;
// Declare the saved_model_reader module - Purpose: Read SavedModel folders
pub mod saved_model_reader;
// Declare the schema_catalog module - Purpose: Hold and apply schemas
pub mod schema_catalog;
// Declare the split_preprocessing module - Purpose: Check client transforms
pub mod split_preprocessing;
// Declare the statistic_operation_catalog module - Purpose: Classify statistics
pub mod statistic_operation_catalog;
// Declare the storage_adapter module - Purpose: Hide storage platforms
pub mod storage_adapter;
// Declare the svg_writer module - Purpose: Draw SVG
pub mod svg_writer;
// Declare the tensor_decoder module - Purpose: Read constants
pub mod tensor_decoder;
// Declare the transform_function_reader module - Purpose: Read transform exports
pub mod transform_function_reader;
// Declare the verify_boundary_command module - Purpose: Judge boundaries
pub mod verify_boundary_command;
// Declare the violation_builder module - Purpose: Make violations
pub mod violation_builder;
// Declare the waiver_command module - Purpose: List waivers
pub mod waiver_command;
// Declare the waiver_registry module - Purpose: Apply waivers
pub mod waiver_registry;

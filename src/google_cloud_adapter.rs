// Module google_cloud_adapter: builds a Google Cloud Storage client using the platform standard credential search - Purpose: Keep every Google detail in this one file so the core never names Google
// Import the client type and runtime - Purpose: Wrap the store as a tool client
use crate::cloud_object_adapter::ObjectClient;
// Import the client wrapper - Purpose: Pair the store with the runtime
use crate::object_store_client::object_store_client_new;
// Import the Google builder - Purpose: Create the store
use object_store::gcp::GoogleCloudStorageBuilder;
// Import the shared pointers - Purpose: Share the store and runtime
use std::rc::Rc;
// Import the runtime pointer type - Purpose: Share the runtime between clients
use std::sync::Arc;
// Function google_cloud_adapter_build_client takes a builder, a bucket, and a runtime and returns a client - Purpose: Let tests pass a builder that holds fake settings instead of the environment
// Define a function called google_cloud_adapter_build_client - Purpose: Finish the builder and wrap the store
pub fn google_cloud_adapter_build_client(builder: GoogleCloudStorageBuilder, bucket: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Build the store for the bucket - Purpose: Credentials come from the builder settings
    let store = builder.with_bucket_name(bucket).build().map_err(|failure| crate::object_store_client::object_store_client_redact(&failure.to_string()))?;
    // Return the wrapped client - Purpose: Hand it to the adapter
    Ok(Rc::new(object_store_client_new(Arc::new(store), runtime)))
}
// Function google_cloud_adapter_emulator_url takes the text of the emulator host variable and returns a base address - Purpose: Follow the standard STORAGE_EMULATOR_HOST convention, which may or may not include the scheme
// Define a function called google_cloud_adapter_emulator_url - Purpose: Turn the host text into an address
pub fn google_cloud_adapter_emulator_url(host: &str) -> String {
    // Remove blanks and a trailing slash - Purpose: Accept sloppy values
    let trimmed = host.trim().trim_end_matches('/');
    // Conditional block: keep a written scheme, otherwise assume plain http - Purpose: Local emulators rarely use tls
    // Check for a scheme - Purpose: Detect the two forms
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        // Return the address unchanged - Purpose: The user chose the scheme
        return trimmed.to_string();
    }
    // Return the host with plain http - Purpose: The documented default of the emulator convention
    format!("http://{}", trimmed)
}
// Function google_cloud_adapter_apply_emulator_host takes a builder and the host variable value and returns the builder - Purpose: Point the builder at an emulator without ever accepting a secret
// Define a function called google_cloud_adapter_apply_emulator_host - Purpose: Apply the emulator convention
pub fn google_cloud_adapter_apply_emulator_host(builder: GoogleCloudStorageBuilder, host: Option<&str>) -> GoogleCloudStorageBuilder {
    // Conditional block: with no usable host the builder is unchanged - Purpose: Production runs never change
    // Check the value - Purpose: Detect an absent or blank variable
    let Some(host) = host.filter(|text| !text.trim().is_empty()) else { return builder };
    // Take the address - Purpose: The emulator base address
    let address = google_cloud_adapter_emulator_url(host);
    // Describe an anonymous account that disables token requests - Purpose: The documented way to run the storage crate against an emulator; every secret field is empty on purpose, so nothing secret is read, sent, or logged
    let anonymous = format!("{{\"gcs_base_url\": \"{}\", \"disable_oauth\": true, \"client_email\": \"\", \"private_key_id\": \"\", \"private_key\": \"\"}}", address);
    // Point the builder at the emulator and allow plain http when the address uses it - Purpose: Emulators answer on this computer without tls
    builder.with_base_url(&address).with_service_account_key(anonymous).with_config(object_store::gcp::GoogleConfigKey::Client(object_store::ClientConfigKey::AllowHttp), if address.starts_with("http://") { "true" } else { "false" })
}
// Function google_cloud_adapter_build_from_environment takes a bucket and a runtime and returns a client - Purpose: Use the standard Google credential search of environment variables, credential files, and the attached service identity, or the standard emulator host variable when it is set
// Define a function called google_cloud_adapter_build_from_environment - Purpose: Build the production client
pub fn google_cloud_adapter_build_from_environment(bucket: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Read the emulator host variable - Purpose: The standard convention of the Google client libraries
    let emulator = std::env::var("STORAGE_EMULATOR_HOST").ok();
    // Build from the environment, pointing at the emulator when asked - Purpose: The core never sees a credential
    google_cloud_adapter_build_client(google_cloud_adapter_apply_emulator_host(GoogleCloudStorageBuilder::from_env(), emulator.as_deref()), bucket, runtime)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the emulator address tests
mod tests {
    // Import the parent items - Purpose: Call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called emulator_url_accepts_host_only_and_written_schemes - Purpose: Check both forms of the convention
    fn emulator_url_accepts_host_only_and_written_schemes() {
        // Assert a bare host gets plain http - Purpose: The convention
        assert_eq!(google_cloud_adapter_emulator_url("127.0.0.1:4443"), "http://127.0.0.1:4443");
        // Assert a written scheme is kept and a trailing slash removed - Purpose: Respect the user
        assert_eq!(google_cloud_adapter_emulator_url(" https://localhost:9023/ "), "https://localhost:9023");
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called blank_or_absent_emulator_host_changes_nothing - Purpose: Production runs must not be redirected by accident
    fn blank_or_absent_emulator_host_changes_nothing() {
        // Loop block: absent and blank values - Purpose: Both mean no emulator
        // For each value - Purpose: Check it
        for value in [None, Some(""), Some("  ")] {
            // Apply the value - Purpose: Build the builder
            let builder = google_cloud_adapter_apply_emulator_host(GoogleCloudStorageBuilder::new(), value);
            // Assert no base address was set - Purpose: Unchanged builder
            assert_eq!(builder.get_config_value(&object_store::gcp::GoogleConfigKey::BaseUrl), None);
        }
        // Apply a real value - Purpose: The builder changes
        let pointed = google_cloud_adapter_apply_emulator_host(GoogleCloudStorageBuilder::new(), Some("127.0.0.1:4443"));
        // Assert the base address was set - Purpose: The emulator is used
        assert_eq!(pointed.get_config_value(&object_store::gcp::GoogleConfigKey::BaseUrl), Some("http://127.0.0.1:4443".to_string()));
    }
}

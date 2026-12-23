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
// Function google_cloud_adapter_build_from_environment takes a bucket and a runtime and returns a client - Purpose: Use the standard Google credential search of environment variables, credential files, and the attached service identity
// Define a function called google_cloud_adapter_build_from_environment - Purpose: Build the production client
pub fn google_cloud_adapter_build_from_environment(bucket: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Build from the environment - Purpose: The core never sees a credential
    google_cloud_adapter_build_client(GoogleCloudStorageBuilder::from_env(), bucket, runtime)
}

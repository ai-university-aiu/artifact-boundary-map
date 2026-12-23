// Module amazon_web_services_adapter: builds an Amazon Simple Storage Service client using the platform standard credential search - Purpose: Keep every Amazon detail in this one file so the core never names Amazon
// Import the client type - Purpose: Return the tool's own interface
use crate::cloud_object_adapter::ObjectClient;
// Import the client wrapper and the redaction helper - Purpose: Pair the store with the runtime and clean failures
use crate::object_store_client::{object_store_client_new, object_store_client_redact};
// Import the Amazon builder - Purpose: Create the store
use object_store::aws::AmazonS3Builder;
// Import the shared pointer - Purpose: Hand back a shared client
use std::rc::Rc;
// Import the runtime pointer type - Purpose: Share the runtime between clients
use std::sync::Arc;
// Function amazon_web_services_adapter_build_client takes a builder, a bucket, and a runtime and returns a client - Purpose: Let tests pass a builder that points at a local mock instead of the environment
// Define a function called amazon_web_services_adapter_build_client - Purpose: Finish the builder and wrap the store
pub fn amazon_web_services_adapter_build_client(builder: AmazonS3Builder, bucket: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Build the store for the bucket - Purpose: Credentials come from the builder settings
    let store = builder.with_bucket_name(bucket).build().map_err(|failure| object_store_client_redact(&failure.to_string()))?;
    // Return the wrapped client - Purpose: Hand it to the adapter
    Ok(Rc::new(object_store_client_new(Arc::new(store), runtime)))
}
// Function amazon_web_services_adapter_build_from_environment takes a bucket and a runtime and returns a client - Purpose: Use the standard Amazon credential search of environment variables, credential files, and the attached service identity
// Define a function called amazon_web_services_adapter_build_from_environment - Purpose: Build the production client
pub fn amazon_web_services_adapter_build_from_environment(bucket: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Build from the environment - Purpose: The core never sees a credential
    amazon_web_services_adapter_build_client(AmazonS3Builder::from_env(), bucket, runtime)
}

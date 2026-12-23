// Module microsoft_azure_adapter: builds an Azure Blob Storage client using the platform standard credential search - Purpose: Keep every Azure detail in this one file so the core never names Azure
// Import the client type - Purpose: Return the tool's own interface
use crate::cloud_object_adapter::ObjectClient;
// Import the client wrapper and the redaction helper - Purpose: Pair the store with the runtime and clean failures
use crate::object_store_client::{object_store_client_new, object_store_client_redact};
// Import the Azure builder - Purpose: Create the store
use object_store::azure::MicrosoftAzureBuilder;
// Import the shared pointer - Purpose: Hand back a shared client
use std::rc::Rc;
// Import the runtime pointer type - Purpose: Share the runtime between clients
use std::sync::Arc;
// Function microsoft_azure_adapter_build_client takes a builder, a container, an account, and a runtime and returns a client - Purpose: Let tests pass a builder that holds fake settings instead of the environment
// Define a function called microsoft_azure_adapter_build_client - Purpose: Finish the builder and wrap the store
pub fn microsoft_azure_adapter_build_client(builder: MicrosoftAzureBuilder, container: &str, account: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Build the store for the account and container - Purpose: The account comes from the location, credentials from the builder settings
    let store = builder.with_account(account).with_container_name(container).build().map_err(|failure| object_store_client_redact(&failure.to_string()))?;
    // Return the wrapped client - Purpose: Hand it to the adapter
    Ok(Rc::new(object_store_client_new(Arc::new(store), runtime)))
}
// Function microsoft_azure_adapter_build_from_environment takes a container, an account, and a runtime and returns a client - Purpose: Use the standard Azure credential search of environment variables, credential files, and the attached service identity
// Define a function called microsoft_azure_adapter_build_from_environment - Purpose: Build the production client
pub fn microsoft_azure_adapter_build_from_environment(container: &str, account: &str, runtime: Arc<tokio::runtime::Runtime>) -> Result<Rc<dyn ObjectClient>, String> {
    // Build from the environment - Purpose: The core never sees a credential
    microsoft_azure_adapter_build_client(MicrosoftAzureBuilder::from_env(), container, account, runtime)
}

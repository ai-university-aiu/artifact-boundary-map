// Module cloud_adapter_factory: chooses the platform adapter for each cloud location and shares one request runtime - Purpose: The one place that links the neutral adapter to the three platform files
// Import the client trait and factory trait - Purpose: Implement the factory interface
use crate::cloud_object_adapter::{ObjectClient, ObjectClientFactory};
// Import the object store runtime builder - Purpose: Start the shared runtime on first use
use crate::object_store_client::object_store_client_runtime;
// Import the location types and names - Purpose: Choose by platform and name the missing feature
use crate::storage_location::{storage_location_feature_name, CloudLocation, CloudPlatform};
// Import the cell - Purpose: Create the runtime once behind a shared reference
use std::cell::RefCell;
// Import the shared pointers - Purpose: Share the runtime and clients
use std::rc::Rc;
// Import the runtime pointer - Purpose: Share the runtime between clients
use std::sync::Arc;
// Define a structure called CloudAdapterFactory - Purpose: Hold the shared runtime that drives every request
pub struct CloudAdapterFactory {
    // Field runtime - Purpose: Started on first use so local runs never start it
    runtime: RefCell<Option<Arc<tokio::runtime::Runtime>>>,
}
// Implement construction for CloudAdapterFactory - Purpose: Create an idle factory
impl CloudAdapterFactory {
    // Define new - Purpose: Create the factory with no runtime yet
    pub fn new() -> CloudAdapterFactory {
        // Return the factory - Purpose: The runtime starts on first use
        CloudAdapterFactory { runtime: RefCell::new(None) }
    }
    // Define shared_runtime - Purpose: Start the runtime once and reuse it
    fn shared_runtime(&self) -> Result<Arc<tokio::runtime::Runtime>, String> {
        // Conditional block: start the runtime when none exists - Purpose: Create it once
        // Check the cell - Purpose: Detect the first use
        if self.runtime.borrow().is_none() {
            // Start the runtime - Purpose: Drive the requests
            *self.runtime.borrow_mut() = Some(object_store_client_runtime()?);
        }
        // Return a copy of the pointer - Purpose: Share the runtime
        self.runtime.borrow().clone().ok_or_else(|| "the request runtime is missing".to_string())
    }
}
// Implement Default for CloudAdapterFactory - Purpose: Satisfy the usual constructor convention
impl Default for CloudAdapterFactory {
    // Define default - Purpose: Delegate to new
    fn default() -> Self {
        // Return a new factory - Purpose: Same as new
        CloudAdapterFactory::new()
    }
}
// Implement ObjectClientFactory for CloudAdapterFactory - Purpose: Serve every platform from one factory
impl ObjectClientFactory for CloudAdapterFactory {
    // Define client_for - Purpose: Pick the platform file for the location
    fn client_for(&self, location: &CloudLocation) -> Result<Rc<dyn ObjectClient>, String> {
        // Match block: choose the platform adapter - Purpose: Each platform lives in its own file behind its own feature
        match location.platform {
            // Google Cloud Storage when built - Purpose: Optional feature
            #[cfg(feature = "google_cloud")]
            // Handle the platform below - Purpose: Give the arm its own line of explanation
            CloudPlatform::GoogleCloud => crate::google_cloud_adapter::google_cloud_adapter_build_from_environment(&location.container, self.shared_runtime()?),
            // Amazon Simple Storage Service when built - Purpose: Optional feature
            #[cfg(feature = "amazon_web_services")]
            // Handle the platform below - Purpose: Give the arm its own line of explanation
            CloudPlatform::AmazonWebServices => crate::amazon_web_services_adapter::amazon_web_services_adapter_build_from_environment(&location.container, self.shared_runtime()?),
            // Azure Blob Storage when built - Purpose: Optional feature
            #[cfg(feature = "microsoft_azure")]
            // Handle the platform below - Purpose: Give the arm its own line of explanation
            CloudPlatform::MicrosoftAzure => crate::microsoft_azure_adapter::microsoft_azure_adapter_build_from_environment(&location.container, location.account.as_deref().unwrap_or_default(), self.shared_runtime()?),
            // Any platform whose feature is missing - Purpose: Fail closed and name the feature
            #[allow(unreachable_patterns)]
            // Handle the platform below - Purpose: Give the arm its own line of explanation
            other => Err(format!("this program was built without the {} feature", storage_location_feature_name(other))),
        }
    }
}
// Function cloud_adapter_factory_platform_list returns the three platforms - Purpose: Let tests loop over every platform
// Define a function called cloud_adapter_factory_platform_list - Purpose: List the platforms
pub fn cloud_adapter_factory_platform_list() -> [CloudPlatform; 3] {
    // Return the three platforms - Purpose: One list
    [CloudPlatform::GoogleCloud, CloudPlatform::AmazonWebServices, CloudPlatform::MicrosoftAzure]
}

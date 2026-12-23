// Module rest_interface: the web interface of the serve command - Purpose: Hide the web framework; this build does not include it
// Import the flags type - Purpose: Take the same arguments as the other commands
use crate::command_line::Flags;
// Import the error helpers - Purpose: Report honestly that serve is not built
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Function rest_interface_serve takes flags and reports that the web interface is not built into version 0.1.0 - Purpose: Never pretend to serve requests
// Define a function called rest_interface_serve - Purpose: Answer the serve command
pub fn rest_interface_serve(_flags: &Flags) -> Outcome<i32> {
    // Return an unsupported_format error - Purpose: Fail closed and say so plainly
    Err(error_model_new(ErrorKind::UnsupportedFormat, "The serve command is not built into version 0.1.0 of this tool.", "", "Use the command line, which returns the same documents, or wait for a later version."))
}

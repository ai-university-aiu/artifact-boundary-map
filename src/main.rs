// Program root: calls the command_line module and exits with the code it returns - Purpose: Keep the program file free of logic
// Import the real clock - Purpose: Read the time when --as_of is absent
use artifact_boundary_map::clock::SystemClock;
// Import the command line entry and the console - Purpose: Run the command
use artifact_boundary_map::command_line::{command_line_run, ConsoleSink};
// Define the main function - Purpose: Start the program
fn main() {
    // Silence the default panic message - Purpose: Never print a stack trace by default
    std::panic::set_hook(Box::new(|_| {}));
    // Collect the arguments after the program name - Purpose: Pass them to the command line
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    // Run the command inside a panic guard - Purpose: Turn crashes into exit code four
    let outcome = std::panic::catch_unwind(|| command_line_run(&arguments, &SystemClock, &ConsoleSink));
    // Match block: a normal return gives its code and a panic gives four - Purpose: Never let an internal fault look like a pass
    // Choose the exit code - Purpose: Follow the Specification
    let code = match outcome { Ok(code) => code, Err(_) => { eprintln!("{{\"error_code\":\"internal_failure\",\"hint\":\"Report this problem.\",\"location\":\"\",\"message\":\"The tool failed inside and cannot give a verdict.\"}}"); 4 } };
    // Exit with the code - Purpose: Tell the caller the result
    std::process::exit(code);
}

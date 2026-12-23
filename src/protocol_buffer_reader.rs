// Module protocol_buffer_reader: decodes the protocol buffer wire format - Purpose: Read model files with no TensorFlow and no code generator, and hide the binary details
// Import the error helpers - Purpose: Report truncated or malformed bytes in the shared form
use crate::error_model::{error_model_new, ErrorKind, Outcome};
// Derive debug printing, copying, and equality - Purpose: Let tests compare decoded values
#[derive(Debug, Clone, Copy, PartialEq)]
// Define an enumeration called WireValue - Purpose: Hold the three shapes a field value can take
pub enum WireValue<'a> {
    // Variant Varint - Purpose: Whole numbers, booleans, and enumerations
    Varint(u64),
    // Variant Bytes - Purpose: Text, byte strings, and nested messages
    Bytes(&'a [u8]),
    // Variant Fixed - Purpose: Fixed-width numbers such as floats, kept as raw bits
    Fixed(u64),
}
// Derive debug printing, copying, and equality - Purpose: Let tests compare decoded fields
#[derive(Debug, Clone, Copy, PartialEq)]
// Define a structure called WireField - Purpose: Pair a field number with its value
pub struct WireField<'a> {
    // Field number - Purpose: Say which field of the message this is
    pub number: u32,
    // Field value - Purpose: Carry the decoded value
    pub value: WireValue<'a>,
}
// Function protocol_buffer_reader_corrupt takes a reason and returns an error - Purpose: Report every malformed file in one wording
// Define a function called protocol_buffer_reader_corrupt - Purpose: Build the shared input_unreadable error
fn protocol_buffer_reader_corrupt(reason: &str, location: &str) -> crate::error_model::BoundaryError {
    // Return an input_unreadable error - Purpose: Never crash on hostile bytes
    error_model_new(ErrorKind::InputUnreadable, &format!("The model file could not be understood because {}.", reason), location, "Check that the file is a complete export and was not cut short.")
}
// Function protocol_buffer_reader_read_varint takes bytes and a position and returns the number and the next position - Purpose: Decode the variable-length integers of the format
// Define a function called protocol_buffer_reader_read_varint - Purpose: Read one varint safely
fn protocol_buffer_reader_read_varint(bytes: &[u8], mut position: usize, location: &str) -> Outcome<(u64, usize)> {
    // Create a number called result with initial value zero - Purpose: Build the value seven bits at a time
    let mut result: u64 = 0;
    // Loop block: read up to ten bytes, each holding seven bits - Purpose: Stop long varints that no valid file contains
    // For each seven-bit group - Purpose: Bound the loop to ten bytes
    for shift in (0..70).step_by(7) {
        // Conditional block: if the bytes run out, the file is truncated - Purpose: Fail with a clear error instead of reading past the end
        // Check the position against the length - Purpose: Detect truncation
        if position >= bytes.len() {
            // Return an error - Purpose: Reject truncated files
            return Err(protocol_buffer_reader_corrupt("it ends in the middle of a number", location));
        }
        // Take the next byte - Purpose: Read its seven bits
        let byte = bytes[position];
        // Move to the next position - Purpose: Advance through the input
        position += 1;
        // Add the seven bits at the current shift - Purpose: Build the number
        result |= ((byte & 0x7f) as u64) << shift;
        // Conditional block: if the high bit is clear, the number is complete - Purpose: Stop at the last byte
        // Check the continuation bit - Purpose: Detect the last byte
        if byte & 0x80 == 0 {
            // Return the number and the next position - Purpose: Hand back the decoded value
            return Ok((result, position));
        }
    }
    // Return an error - Purpose: Reject overlong numbers
    Err(protocol_buffer_reader_corrupt("a number is longer than ten bytes", location))
}
// Function protocol_buffer_reader_parse_fields takes the bytes of one message and returns its fields in order - Purpose: Decode one level of a message without any schema
// Define a function called protocol_buffer_reader_parse_fields - Purpose: Split a message into fields
pub fn protocol_buffer_reader_parse_fields<'a>(bytes: &'a [u8], location: &str) -> Outcome<Vec<WireField<'a>>> {
    // Create an empty list of fields - Purpose: Collect the decoded fields
    let mut fields: Vec<WireField> = Vec::new();
    // Create a number called position with initial value zero - Purpose: Walk through the bytes
    let mut position: usize = 0;
    // Loop block: while bytes remain, decode one field - Purpose: Visit every field of the message
    // Check that bytes remain - Purpose: Stop at the end of the message
    while position < bytes.len() {
        // Read the tag number - Purpose: Learn the field number and wire type
        let (tag, after_tag) = protocol_buffer_reader_read_varint(bytes, position, location)?;
        // Move past the tag - Purpose: Advance through the input
        position = after_tag;
        // Take the field number from the tag - Purpose: Identify the field
        let number = (tag >> 3) as u32;
        // Conditional block: field number zero is never valid - Purpose: Reject garbage early
        // Check for field number zero - Purpose: Detect corrupt input
        if number == 0 {
            // Return an error - Purpose: Reject corrupt input
            return Err(protocol_buffer_reader_corrupt("it holds a field numbered zero", location));
        }
        // Match block: decode the value by its wire type - Purpose: Handle each of the supported shapes
        // Select by the wire type - Purpose: Choose the decoder
        let value = match tag & 7 {
            // Wire type zero is a varint - Purpose: Decode whole numbers
            0 => { let (number_value, next) = protocol_buffer_reader_read_varint(bytes, position, location)?; position = next; WireValue::Varint(number_value) }
            // Wire type two is length-delimited - Purpose: Decode nested messages and strings
            2 => {
                // Read the length - Purpose: Know how many bytes follow
                let (length, next) = protocol_buffer_reader_read_varint(bytes, position, location)?;
                // Compute the end and check it is inside the file - Purpose: Reject truncated or lying lengths
                let end = next.checked_add(length as usize).filter(|end| *end <= bytes.len()).ok_or_else(|| protocol_buffer_reader_corrupt("a field is longer than the file", location))?;
                // Take the slice - Purpose: Hand out the value without copying
                let slice = &bytes[next..end];
                // Move past the value - Purpose: Advance through the input
                position = end;
                // Produce the bytes value - Purpose: Return the decoded value
                WireValue::Bytes(slice)
            }
            // Wire types one and five are fixed width - Purpose: Decode doubles and floats as raw bits
            1 | 5 => {
                // Choose the width - Purpose: Know how many bytes to take
                let width = if tag & 7 == 1 { 8 } else { 4 };
                // Conditional block: if fewer bytes remain than the width, the file is truncated - Purpose: Fail safely
                // Check the remaining length - Purpose: Detect truncation
                if position + width > bytes.len() {
                    // Return an error - Purpose: Reject truncated files
                    return Err(protocol_buffer_reader_corrupt("it ends in the middle of a fixed-width number", location));
                }
                // Create a number called bits with initial value zero - Purpose: Assemble little-endian bytes
                let mut bits: u64 = 0;
                // Add each byte at its shift - Purpose: Build the raw bits
                for index in 0..width { bits |= (bytes[position + index] as u64) << (8 * index); }
                // Move past the value - Purpose: Advance through the input
                position += width;
                // Produce the fixed value - Purpose: Return the decoded value
                WireValue::Fixed(bits)
            }
            // Any other wire type is refused - Purpose: Fail closed on unknown encodings
            _ => return Err(protocol_buffer_reader_corrupt("it uses a group, which this reader does not support", location)),
        };
        // Add the field to the list - Purpose: Keep the decoded field
        fields.push(WireField { number, value });
    }
    // Return the fields - Purpose: Hand the decoded message to the caller
    Ok(fields)
}
// Function protocol_buffer_reader_text takes a field value and returns text when it is valid UTF-8 bytes - Purpose: Read names and strings
// Define a function called protocol_buffer_reader_text - Purpose: Convert bytes to text safely
pub fn protocol_buffer_reader_text(value: &WireValue) -> Option<String> {
    // Match block: only byte values can hold text - Purpose: Ignore numbers
    // Select by the value shape - Purpose: Accept only bytes
    match value {
        // Bytes become text when valid - Purpose: Reject invalid text safely
        WireValue::Bytes(slice) => std::str::from_utf8(slice).ok().map(|text| text.to_string()),
        // Other shapes have no text - Purpose: Return none
        _ => None,
    }
}
// Function protocol_buffer_reader_packed_varints takes bytes and returns the numbers packed in them - Purpose: Read packed repeated integers
// Define a function called protocol_buffer_reader_packed_varints - Purpose: Decode packed integer lists
pub fn protocol_buffer_reader_packed_varints(bytes: &[u8], location: &str) -> Outcome<Vec<i64>> {
    // Create an empty list - Purpose: Collect the numbers
    let mut numbers: Vec<i64> = Vec::new();
    // Create a number called position with initial value zero - Purpose: Walk through the bytes
    let mut position: usize = 0;
    // Loop block: while bytes remain, read one varint - Purpose: Decode every packed number
    // Check that bytes remain - Purpose: Stop at the end
    while position < bytes.len() {
        // Read one varint - Purpose: Decode the number
        let (number, next) = protocol_buffer_reader_read_varint(bytes, position, location)?;
        // Add the number, keeping negative values - Purpose: Preserve two's complement values
        numbers.push(number as i64);
        // Move forward - Purpose: Advance through the input
        position = next;
    }
    // Return the numbers - Purpose: Hand them to the caller
    Ok(numbers)
}
// Function protocol_buffer_reader_map_entry takes the bytes of one map entry and returns its key text and value bytes - Purpose: Decode the key and value pairs that maps use on the wire
// Define a function called protocol_buffer_reader_map_entry - Purpose: Read one map entry
pub fn protocol_buffer_reader_map_entry<'a>(bytes: &'a [u8], location: &str) -> Outcome<(String, &'a [u8])> {
    // Create an empty key - Purpose: Hold the entry key
    let mut key = String::new();
    // Create an empty value - Purpose: Hold the entry value
    let mut value: &[u8] = &[];
    // Loop block: for each field of the entry, take field one as key and field two as value - Purpose: Follow the map entry layout
    // For each field - Purpose: Find the key and value
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number - Purpose: Assign key and value
        // Select by number and value - Purpose: Pick the key and value fields
        match (field.number, field.value) {
            // Field one holds the key - Purpose: Record the key text
            (1, WireValue::Bytes(slice)) => key = String::from_utf8_lossy(slice).to_string(),
            // Field two holds the value - Purpose: Record the value bytes
            (2, WireValue::Bytes(slice)) => value = slice,
            // Ignore other fields - Purpose: Tolerate extra fields
            _ => {}
        }
    }
    // Return the key and value - Purpose: Hand the entry to the caller
    Ok((key, value))
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the hostile fixture tests for the decoder
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called decodes_a_varint_a_string_and_a_float - Purpose: Check the three value shapes
    fn decodes_a_varint_a_string_and_a_float() {
        // Create bytes for field one equal to 150, field two equal to hi, and field three equal to 1.0 - Purpose: Provide real encoded input
        let bytes = [0x08, 0x96, 0x01, 0x12, 0x02, b'h', b'i', 0x1d, 0x00, 0x00, 0x80, 0x3f];
        // Decode the bytes - Purpose: Run the code under test
        let fields = protocol_buffer_reader_parse_fields(&bytes, "memory").unwrap();
        // Assert the varint - Purpose: Check varint decoding
        assert_eq!(fields[0].value, WireValue::Varint(150));
        // Assert the string - Purpose: Check length-delimited decoding
        assert_eq!(protocol_buffer_reader_text(&fields[1].value), Some("hi".to_string()));
        // Assert the float bits - Purpose: Check fixed-width decoding
        assert_eq!(fields[2].value, WireValue::Fixed(0x3f800000));
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called truncated_and_malformed_bytes_are_rejected_not_crashed - Purpose: Hostile fixture group
    fn truncated_and_malformed_bytes_are_rejected_not_crashed() {
        // Create a field that claims five bytes but holds one - Purpose: Simulate a cut-off file
        let truncated = [0x12, 0x05, b'a'];
        // Assert truncation is rejected - Purpose: Never read past the end
        assert_eq!(protocol_buffer_reader_parse_fields(&truncated, "memory").unwrap_err().kind, ErrorKind::InputUnreadable);
        // Create a varint that never ends - Purpose: Simulate a hostile number
        let endless = [0x08, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff];
        // Assert it is rejected - Purpose: Bound varint length
        assert!(protocol_buffer_reader_parse_fields(&endless, "memory").is_err());
        // Assert a group wire type is rejected - Purpose: Fail closed on unknown encodings
        assert!(protocol_buffer_reader_parse_fields(&[0x03], "memory").is_err());
        // Assert field number zero is rejected - Purpose: Reject garbage
        assert!(protocol_buffer_reader_parse_fields(&[0x00, 0x01], "memory").is_err());
    }
}

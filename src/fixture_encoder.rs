// Module fixture_encoder: writes protocol buffer bytes - Purpose: Let tests and the fixture generator build real wire-format model files without TensorFlow
// Function fixture_encoder_varint takes a number and returns its varint bytes - Purpose: Encode integers the way the format requires
// Define a function called fixture_encoder_varint - Purpose: Encode one variable-length integer
pub fn fixture_encoder_varint(mut number: u64) -> Vec<u8> {
    // Create an empty byte list - Purpose: Collect the encoded bytes
    let mut bytes: Vec<u8> = Vec::new();
    // Loop block: emit seven bits at a time with the continuation bit set until the last group - Purpose: Follow the varint rule
    // Begin an endless loop - Purpose: Repeat until the number is exhausted
    loop {
        // Take the low seven bits - Purpose: Emit them next
        let low = (number & 0x7f) as u8;
        // Shift the number right by seven bits - Purpose: Move to the next group
        number >>= 7;
        // Conditional block: if more groups remain, set the continuation bit - Purpose: Tell the reader to continue
        // Check that the number is not yet zero - Purpose: Detect more groups
        if number != 0 {
            // Push the byte with the continuation bit - Purpose: Mark that more follow
            bytes.push(low | 0x80);
        // Otherwise this is the last group - Purpose: End the number
        } else {
            // Push the final byte - Purpose: Finish the number
            bytes.push(low);
            // Return the encoded bytes - Purpose: Hand them to the caller
            return bytes;
        }
    }
}
// Function fixture_encoder_varint_field takes a field number and a value and returns the encoded field - Purpose: Write numeric fields
// Define a function called fixture_encoder_varint_field - Purpose: Encode a whole-number field
pub fn fixture_encoder_varint_field(number: u32, value: u64) -> Vec<u8> {
    // Write the tag with wire type zero - Purpose: Say which field follows
    let mut bytes = fixture_encoder_varint(((number as u64) << 3) | 0);
    // Append the value - Purpose: Complete the field
    bytes.extend(fixture_encoder_varint(value));
    // Return the bytes - Purpose: Hand them to the caller
    bytes
}
// Function fixture_encoder_bytes_field takes a field number and bytes and returns the encoded field - Purpose: Write strings and nested messages
// Define a function called fixture_encoder_bytes_field - Purpose: Encode a length-delimited field
pub fn fixture_encoder_bytes_field(number: u32, payload: &[u8]) -> Vec<u8> {
    // Write the tag with wire type two - Purpose: Say which field follows
    let mut bytes = fixture_encoder_varint(((number as u64) << 3) | 2);
    // Append the length - Purpose: Tell the reader how many bytes follow
    bytes.extend(fixture_encoder_varint(payload.len() as u64));
    // Append the payload - Purpose: Complete the field
    bytes.extend_from_slice(payload);
    // Return the bytes - Purpose: Hand them to the caller
    bytes
}
// Function fixture_encoder_map_entry takes a key and value bytes and returns a map entry message - Purpose: Write attribute and signature maps
// Define a function called fixture_encoder_map_entry - Purpose: Encode one map entry
pub fn fixture_encoder_map_entry(key: &str, value: &[u8]) -> Vec<u8> {
    // Write the key as field one - Purpose: Follow the map entry layout
    let mut bytes = fixture_encoder_bytes_field(1, key.as_bytes());
    // Write the value as field two - Purpose: Follow the map entry layout
    bytes.extend(fixture_encoder_bytes_field(2, value));
    // Return the bytes - Purpose: Hand them to the caller
    bytes
}

// Module tensor_decoder: reads the small constant tensors of a TensorFlow graph - Purpose: Learn which axes a reduction uses and which file a table loads, without running anything
// Import the result type - Purpose: Return decoding failures in the shared form
use crate::error_model::Outcome;
// Import the decoder helpers - Purpose: Walk the tensor message
use crate::protocol_buffer_reader::{protocol_buffer_reader_packed_varints, protocol_buffer_reader_parse_fields, protocol_buffer_reader_text, WireValue};
// Derive debug printing, cloning, and defaults - Purpose: Let callers hold empty results
#[derive(Debug, Clone, Default)]
// Define a structure called DecodedConstant - Purpose: Hold what could be read from a constant tensor
pub struct DecodedConstant {
    // Field integers - Purpose: Whole number values such as reduction axes
    pub integers: Vec<i64>,
    // Field strings - Purpose: Text values such as vocabulary file names
    pub strings: Vec<String>,
    // Field floats - Purpose: Numbers used as arithmetic operands, such as a mean or an identity value
    pub floats: Vec<f64>,
}
// Function tensor_decoder_decode_constant takes the bytes of a TensorProto and returns its integer and text values - Purpose: Read axes and file names from constant operations
// Define a function called tensor_decoder_decode_constant - Purpose: Decode one constant tensor
pub fn tensor_decoder_decode_constant(bytes: &[u8], location: &str) -> Outcome<DecodedConstant> {
    // Create an empty result - Purpose: Collect values
    let mut decoded = DecodedConstant::default();
    // Create a number called data_type with initial value zero - Purpose: Know how to read raw content
    let mut data_type: u64 = 0;
    // Create empty raw content - Purpose: Hold tensor_content bytes
    let mut content: &[u8] = &[];
    // Loop block: for each field of the tensor, collect the values it holds - Purpose: Support both packed lists and raw content
    // For each field - Purpose: Visit the whole message
    for field in protocol_buffer_reader_parse_fields(bytes, location)? {
        // Match block: select by field number and value shape - Purpose: Handle each storage form
        // Select by number and value - Purpose: Pick the right decoder
        match (field.number, field.value) {
            // Field one is the data type - Purpose: Remember it for raw content
            (1, WireValue::Varint(kind)) => data_type = kind,
            // Field four is the raw content - Purpose: Remember it for decoding below
            (4, WireValue::Bytes(raw)) => content = raw,
            // Fields seven and ten hold packed integers - Purpose: Read the integer list
            (7, WireValue::Bytes(packed)) | (10, WireValue::Bytes(packed)) => decoded.integers.extend(protocol_buffer_reader_packed_varints(packed, location)?),
            // Unpacked integers arrive one by one - Purpose: Read them too
            (7, WireValue::Varint(number)) | (10, WireValue::Varint(number)) => decoded.integers.push(number as i64),
            // Field eight holds strings - Purpose: Read file names
            (8, value) => decoded.strings.extend(protocol_buffer_reader_text(&value)),
            // Field five holds single precision numbers, packed - Purpose: Read a constant used as an arithmetic operand
            (5, WireValue::Bytes(packed)) => decoded.floats.extend(packed.chunks_exact(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])) as f64)),
            // Field five holds a single precision number, written on its own - Purpose: Read a writer that does not pack a lone value
            (5, WireValue::Fixed(bits)) => decoded.floats.push(f32::from_bits(bits as u32) as f64),
            // Field six holds double precision numbers, packed - Purpose: Read a constant used as an arithmetic operand
            (6, WireValue::Bytes(packed)) => decoded.floats.extend(packed.chunks_exact(8).map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))),
            // Field six holds a double precision number, written on its own - Purpose: Read a writer that does not pack a lone value
            (6, WireValue::Fixed(bits)) => decoded.floats.push(f64::from_bits(bits)),
            // Ignore other fields - Purpose: Tolerate shapes and versions
            _ => {}
        }
    }
    // Conditional block: raw content of 32-bit or 64-bit integers is decoded when no list was given - Purpose: Support the common raw form
    // Check for integer raw content - Purpose: Detect when raw decoding applies
    if decoded.integers.is_empty() && (data_type == 3 || data_type == 9) {
        // Choose the integer width - Purpose: Know how many bytes make one number
        let width = if data_type == 3 { 4 } else { 8 };
        // Loop block: for each chunk of the right width, decode a little-endian integer - Purpose: Read every value
        // For each chunk - Purpose: Visit each number
        for chunk in content.chunks_exact(width) {
            // Create a number called value with initial value zero - Purpose: Assemble the bytes
            let mut value: i64 = 0;
            // Add each byte at its shift - Purpose: Build the little-endian value
            for (index, byte) in chunk.iter().enumerate() { value |= (*byte as i64) << (8 * index); }
            // Conditional block: sign-extend 32-bit values - Purpose: Read negative axes correctly
            // Check the sign bit of a 32-bit value - Purpose: Detect negatives
            if width == 4 && value >= 1 << 31 {
                // Subtract two to the power of 32 - Purpose: Convert to a negative number
                value -= 1 << 32;
            }
            // Add the value - Purpose: Keep it for the caller
            decoded.integers.push(value);
        }
    }
    // Conditional block: raw content of single or double precision numbers is decoded when no list was given - Purpose: Support the common raw form
    // Check for float raw content - Purpose: Detect when raw decoding applies
    if decoded.floats.is_empty() && (data_type == 1 || data_type == 2) {
        // Decode single precision raw content - Purpose: Field one is DT_FLOAT
        if data_type == 1 { decoded.floats.extend(content.chunks_exact(4).map(|chunk| f32::from_le_bytes(chunk.try_into().unwrap_or([0; 4])) as f64)); }
        // Decode double precision raw content - Purpose: Field two is DT_DOUBLE
        else { decoded.floats.extend(content.chunks_exact(8).map(|chunk| f64::from_le_bytes(chunk.try_into().unwrap_or([0; 8])))); }
    }
    // Return the decoded values - Purpose: Hand them to the caller
    Ok(decoded)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the Chicago style decoder tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called reads_raw_and_packed_integers_and_strings - Purpose: Check each storage form
    fn reads_raw_and_packed_integers_and_strings() {
        // Create a tensor with raw content holding 0 and -1 as 32-bit integers - Purpose: Provide real encoded input
        let raw_int32 = [0x08, 0x03, 0x22, 0x08, 0x00, 0x00, 0x00, 0x00, 0xff, 0xff, 0xff, 0xff];
        // Assert both values - Purpose: Check raw decoding and sign extension
        assert_eq!(tensor_decoder_decode_constant(&raw_int32, "memory").unwrap().integers, vec![0, -1]);
        // Create a tensor with packed integers 0 and 1 in field seven - Purpose: Provide a packed list
        let packed = [0x3a, 0x02, 0x00, 0x01];
        // Assert both values - Purpose: Check packed decoding
        assert_eq!(tensor_decoder_decode_constant(&packed, "memory").unwrap().integers, vec![0, 1]);
        // Create a tensor with one string abc in field eight - Purpose: Provide a string
        let text = [0x42, 0x03, b'a', b'b', b'c'];
        // Assert the string - Purpose: Check string decoding
        assert_eq!(tensor_decoder_decode_constant(&text, "memory").unwrap().strings, vec!["abc"]);
    }
}

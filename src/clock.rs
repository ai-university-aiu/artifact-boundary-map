// Module clock: the source of time and the date arithmetic for waivers - Purpose: Hide the system clock so that runs can be repeated exactly
// Import system time types - Purpose: Read the real time when no fixed time is given
use std::time::{SystemTime, UNIX_EPOCH};
// Define a trait called Clock - Purpose: Let tests replace the real time with a fixed or fake time
pub trait Clock {
    // Method now_seconds - Purpose: Report the current time as seconds since 1970 in Coordinated Universal Time
    fn now_seconds(&self) -> i64;
}
// Define a structure called SystemClock - Purpose: The real clock used when no fixed time is given
pub struct SystemClock;
// Implement Clock for SystemClock - Purpose: Provide the real time
impl Clock for SystemClock {
    // Define method now_seconds - Purpose: Read the machine clock
    fn now_seconds(&self) -> i64 {
        // Return seconds since 1970 or zero if the clock is before 1970 - Purpose: Never fail on odd machine clocks
        SystemTime::now().duration_since(UNIX_EPOCH).map(|elapsed| elapsed.as_secs() as i64).unwrap_or(0)
    }
}
// Define a structure called FixedClock holding seconds - Purpose: Provide the time given by the as_of flag and by tests
pub struct FixedClock(pub i64);
// Implement Clock for FixedClock - Purpose: Provide a time that never changes
impl Clock for FixedClock {
    // Define method now_seconds - Purpose: Report the fixed time
    fn now_seconds(&self) -> i64 {
        // Return the stored seconds - Purpose: Make runs repeatable
        self.0
    }
}
// Function clock_days_from_civil takes a year, month, and day and returns days since 1970 - Purpose: Convert calendar dates without any outside library
// Define a function called clock_days_from_civil - Purpose: Do calendar arithmetic by the standard civil-day method
fn clock_days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    // Shift January and February to the previous year - Purpose: Put the leap day at the end of the cycle
    let adjusted_year = if month <= 2 { year - 1 } else { year };
    // Compute the four-hundred-year era - Purpose: Work in repeating cycles
    let era = adjusted_year.div_euclid(400);
    // Compute the year inside the era - Purpose: Position the date inside the cycle
    let year_of_era = adjusted_year.rem_euclid(400);
    // Count months from March - Purpose: Make February the last month
    let month_index = (month + 9) % 12;
    // Compute the day inside the year counted from March - Purpose: Find the date's position in the year
    let day_of_year = (153 * month_index + 2) / 5 + day - 1;
    // Compute the day inside the era - Purpose: Account for leap years
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    // Return days since 1970-01-01 - Purpose: Give a single number for the date
    era * 146097 + day_of_era - 719468
}
// Function clock_parse_instant takes ISO 8601 text and returns seconds since 1970 or none - Purpose: Read waiver dates and the as_of flag
// Define a function called clock_parse_instant - Purpose: Parse dates written as YYYY-MM-DD or YYYY-MM-DDTHH:MM:SSZ
pub fn clock_parse_instant(text: &str) -> Option<i64> {
    // Remove spaces and a trailing Z - Purpose: Accept Coordinated Universal Time text
    let trimmed = text.trim().trim_end_matches('Z');
    // Split the date from the time at the letter T - Purpose: Read the two parts separately
    let mut halves = trimmed.splitn(2, 'T');
    // Take the date part - Purpose: Read year, month, and day
    let date_part = halves.next().unwrap_or("");
    // Take the time part or midnight - Purpose: Allow date-only text
    let time_part = halves.next().unwrap_or("00:00:00");
    // Parse the date numbers - Purpose: Get year, month, and day
    let date_numbers: Vec<i64> = date_part.split('-').filter_map(|piece| piece.parse().ok()).collect();
    // Parse the time numbers - Purpose: Get hour, minute, and second
    let time_numbers: Vec<i64> = time_part.split(':').filter_map(|piece| piece.parse().ok()).collect();
    // Conditional block: reject text that does not have three date numbers and three time numbers or has out of range values - Purpose: Fail closed on malformed dates
    // Check the shape and ranges - Purpose: Detect malformed dates
    if date_numbers.len() != 3 || time_numbers.len() != 3 || !(1..=12).contains(&date_numbers[1]) || !(1..=31).contains(&date_numbers[2]) || time_numbers[0] > 23 || time_numbers[1] > 59 || time_numbers[2] > 59 {
        // Return none - Purpose: Let the caller treat the date as invalid
        return None;
    }
    // Return days times 86400 plus the time of day - Purpose: Give seconds since 1970
    Some(clock_days_from_civil(date_numbers[0], date_numbers[1], date_numbers[2]) * 86400 + time_numbers[0] * 3600 + time_numbers[1] * 60 + time_numbers[2])
}
// Function clock_format_instant takes seconds since 1970 and returns ISO 8601 text - Purpose: Write generated_at in the standard form
// Define a function called clock_format_instant - Purpose: Write Coordinated Universal Time text
pub fn clock_format_instant(seconds: i64) -> String {
    // Compute whole days - Purpose: Find the date
    let days = seconds.div_euclid(86400);
    // Compute seconds inside the day - Purpose: Find the time of day
    let remainder = seconds.rem_euclid(86400);
    // Shift to the civil epoch - Purpose: Start counting from year zero March first
    let shifted = days + 719468;
    // Compute the era - Purpose: Work in repeating cycles
    let era = shifted.div_euclid(146097);
    // Compute the day inside the era - Purpose: Position inside the cycle
    let day_of_era = shifted.rem_euclid(146097);
    // Compute the year inside the era - Purpose: Undo leap year effects
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36524 - day_of_era / 146096) / 365;
    // Compute the day inside the year - Purpose: Find the month next
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    // Compute the month counted from March - Purpose: Find the month
    let month_index = (5 * day_of_year + 2) / 153;
    // Compute the day of the month - Purpose: Finish the date
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    // Convert the month to the calendar month - Purpose: Use January as month one
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    // Compute the calendar year - Purpose: Undo the March shift
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    // Return the formatted text - Purpose: Write ISO 8601 in Coordinated Universal Time
    format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}Z", year, month, day, remainder / 3600, (remainder % 3600) / 60, remainder % 60)
}
// Compile the next module only for tests - Purpose: Keep test code out of the release build
#[cfg(test)]
// Define a test module - Purpose: Hold the clock tests
mod tests {
    // Import everything from the parent module - Purpose: Let tests call the functions under test
    use super::*;
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called known_instants_round_trip - Purpose: Check parsing against known values
    fn known_instants_round_trip() {
        // Assert the epoch is zero - Purpose: Anchor the arithmetic
        assert_eq!(clock_parse_instant("1970-01-01T00:00:00Z"), Some(0));
        // Assert a known recent date - Purpose: Check against an independently computed value
        assert_eq!(clock_parse_instant("2026-12-23T00:00:00Z"), Some(1797984000));
        // Assert formatting gives the date back - Purpose: Check the inverse direction
        assert_eq!(clock_format_instant(1797984000), "2026-12-23T00:00:00Z");
        // Assert nonsense is rejected - Purpose: Fail closed on bad dates
        assert_eq!(clock_parse_instant("not a date"), None);
    }
    // Mark the next function as a test - Purpose: Let cargo test run it
    #[test]
    // Define a test called fixed_clock_never_changes - Purpose: London style check of the fake time boundary
    fn fixed_clock_never_changes() {
        // Create a fixed clock - Purpose: Stand in for the system clock
        let clock = FixedClock(42);
        // Assert the stored time is returned - Purpose: Check repeatability
        assert_eq!(clock.now_seconds(), 42);
    }
}

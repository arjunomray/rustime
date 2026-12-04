const BLANK: [&str; 5] = ["      "; 5];

const DIGITS: [[&str; 5]; 10] = [
    [" 0000 ", "00  00", "00  00", "00  00", " 0000 "],
    ["1111  ", "  11  ", "  11  ", "  11  ", "111111"],
    [" 2222 ", "22  22", "   22 ", "  22  ", "222222"],
    [" 3333 ", "33  33", "   333", "33  33", " 3333 "],
    ["44  44", "44  44", "444444", "    44", "    44"],
    ["55555 ", "55    ", "55555 ", "    55", "55555 "],
    [" 6666 ", "66    ", "66666 ", "66  66", " 6666 "],
    ["777777", "   77 ", "  77  ", " 77   ", "77    "],
    [" 8888 ", "88  88", " 8888 ", "88  88", " 8888 "],
    [" 9999 ", "99  99", " 99999", "    99", " 9999 "],
];

/// Returns the 5-row ASCII art representation for a single decimal digit (`0..=9`).
pub fn digit_art(digit: u64) -> &'static [&'static str; 5] {
    DIGITS.get(digit as usize).unwrap_or(&BLANK)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_digits_have_five_uniform_rows() {
        for digit in 0..=9 {
            let rows = digit_art(digit);
            assert_eq!(rows.len(), 5);
            assert!(rows.iter().all(|row| row.len() == 6));
        }
    }

    #[test]
    fn out_of_range_digit_returns_blank() {
        assert_eq!(digit_art(10), &BLANK);
    }
}

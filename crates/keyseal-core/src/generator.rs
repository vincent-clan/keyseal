use rand::rngs::OsRng;
use rand::Rng;

use crate::error::{CoreError, Result};

const LOWERCASE: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const UPPERCASE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const DIGITS: &[u8] = b"0123456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.?";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordOptions {
    pub length: usize,
    pub lowercase: bool,
    pub uppercase: bool,
    pub digits: bool,
    pub symbols: bool,
}

impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 20,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
        }
    }
}

impl PasswordOptions {
    pub fn sets(&self) -> Vec<&'static [u8]> {
        let mut sets = Vec::with_capacity(4);
        if self.lowercase {
            sets.push(LOWERCASE);
        }
        if self.uppercase {
            sets.push(UPPERCASE);
        }
        if self.digits {
            sets.push(DIGITS);
        }
        if self.symbols {
            sets.push(SYMBOLS);
        }
        sets
    }
}

/// Generates a uniformly shuffled password that contains at least one character
/// from every enabled class.
pub fn generate_password(options: &PasswordOptions) -> Result<String> {
    if !(8..=128).contains(&options.length) {
        return Err(CoreError::InvalidInput("密码长度需在 8 到 128 之间".into()));
    }
    let sets = options.sets();
    if sets.is_empty() {
        return Err(CoreError::InvalidInput("至少选择一种字符类型".into()));
    }
    if options.length < sets.len() {
        return Err(CoreError::InvalidInput(
            "密码长度小于已选字符类型数量".into(),
        ));
    }

    let mut rng = OsRng;
    let mut chars: Vec<u8> = Vec::with_capacity(options.length);
    for set in &sets {
        chars.push(set[rng.gen_range(0..set.len())]);
    }
    let all: Vec<u8> = sets.iter().flat_map(|set| set.iter().copied()).collect();
    while chars.len() < options.length {
        chars.push(all[rng.gen_range(0..all.len())]);
    }
    // Fisher-Yates so required characters do not stay at the front.
    for i in (1..chars.len()).rev() {
        let j = rng.gen_range(0..=i);
        chars.swap(i, j);
    }
    // All alphabets are ASCII.
    Ok(String::from_utf8(chars).expect("ASCII alphabet"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respects_length_and_character_classes() {
        let options = PasswordOptions {
            length: 32,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
        };
        for _ in 0..50 {
            let password = generate_password(&options).unwrap();
            assert_eq!(password.len(), 32);
            assert!(password.bytes().any(|b| LOWERCASE.contains(&b)));
            assert!(password.bytes().any(|b| UPPERCASE.contains(&b)));
            assert!(password.bytes().any(|b| DIGITS.contains(&b)));
            assert!(password.bytes().any(|b| SYMBOLS.contains(&b)));
        }
    }

    #[test]
    fn rejects_empty_alphabet_and_short_length() {
        let none = PasswordOptions {
            length: 16,
            lowercase: false,
            uppercase: false,
            digits: false,
            symbols: false,
        };
        assert!(generate_password(&none).is_err());
        let short = PasswordOptions {
            length: 4,
            ..PasswordOptions::default()
        };
        assert!(generate_password(&short).is_err());
    }
}

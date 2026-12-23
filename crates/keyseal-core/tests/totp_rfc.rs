use data_encoding::BASE32_NOPAD;
use keyseal_core::{TotpAlgorithm, TotpConfig};

fn secret_b32(seed: &[u8]) -> String {
    BASE32_NOPAD.encode(seed)
}

#[test]
fn rfc6238_sha1_test_vectors() {
    let config = TotpConfig::new(
        "RFC",
        "sha1",
        &secret_b32(b"12345678901234567890"),
        TotpAlgorithm::Sha1,
        8,
        30,
    )
    .unwrap();
    let vectors = [
        (59u64, "94287082"),
        (1_111_111_109, "07081804"),
        (1_111_111_111, "14050471"),
        (1_234_567_890, "89005924"),
        (2_000_000_000, "69279037"),
        (20_000_000_000, "65353130"),
    ];
    for (time, expected) in vectors {
        assert_eq!(config.code_at(time).unwrap().code, expected, "T={time}");
    }
}

#[test]
fn rfc6238_sha256_test_vectors() {
    let config = TotpConfig::new(
        "RFC",
        "sha256",
        &secret_b32(b"12345678901234567890123456789012"),
        TotpAlgorithm::Sha256,
        8,
        30,
    )
    .unwrap();
    let vectors = [
        (59u64, "46119246"),
        (1_111_111_109, "68084774"),
        (1_111_111_111, "67062674"),
        (1_234_567_890, "91819424"),
        (2_000_000_000, "90698825"),
        (20_000_000_000, "77737706"),
    ];
    for (time, expected) in vectors {
        assert_eq!(config.code_at(time).unwrap().code, expected, "T={time}");
    }
}

#[test]
fn rfc6238_sha512_test_vectors() {
    let seed = b"1234567890123456789012345678901234567890123456789012345678901234";
    let config = TotpConfig::new(
        "RFC",
        "sha512",
        &secret_b32(seed),
        TotpAlgorithm::Sha512,
        8,
        30,
    )
    .unwrap();
    let vectors = [
        (59u64, "90693936"),
        (1_111_111_109, "25091201"),
        (1_111_111_111, "99943326"),
        (1_234_567_890, "93441116"),
        (2_000_000_000, "38618901"),
        (20_000_000_000, "47863826"),
    ];
    for (time, expected) in vectors {
        assert_eq!(config.code_at(time).unwrap().code, expected, "T={time}");
    }
}

#[test]
fn six_digit_code_and_countdown_match_counter() {
    let config = TotpConfig::new(
        "GitHub",
        "alice",
        "JBSWY3DPEHPK3PXP",
        TotpAlgorithm::Sha1,
        6,
        30,
    )
    .unwrap();
    let code = config.code_at(30 * 100 + 7).unwrap();
    assert_eq!(code.code.len(), 6);
    assert_eq!(code.remaining, 23);
    assert_eq!(code.period, 30);
    assert_eq!(code.pretty().len(), 7);
    assert!(code.fraction_remaining() > 0.7 && code.fraction_remaining() < 0.8);

    let boundary = config.code_at(30 * 100 + 30).unwrap();
    assert_eq!(boundary.remaining, 30);
}

#[test]
fn sixty_second_period_is_supported() {
    let config = TotpConfig::new(
        "Example",
        "alice",
        "JBSWY3DPEHPK3PXP",
        TotpAlgorithm::Sha1,
        6,
        60,
    )
    .unwrap();
    let first = config.code_at(600 + 1).unwrap();
    let late = config.code_at(600 + 59).unwrap();
    let next = config.code_at(660).unwrap();
    assert_eq!(first.code, late.code);
    assert_eq!(late.remaining, 1);
    assert_ne!(first.code, next.code);
    assert_eq!(next.remaining, 60);
}

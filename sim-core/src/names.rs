//! Deterministic syllable-based name generator.
//!
//! Everyone in the world is named by this generator: syllables drawn from a
//! per-faction palette (five distinct phonological flavors, one per clan
//! faction), so a River-Bend name sounds nothing like a Flint-Ridge name.
//! Same seed → same names; the generator only ever draws from the seeded
//! [`FastRng`], never from a wall clock or a hash map iteration order.

use crate::grid::FastRng;

/// Onset consonants per faction (index = faction id, clamped mod 5).
const ONSETS: [&str; 5] = [
    "m n l s th r k p t v",
    "b d g h k t w br dr gr",
    "k t s r z sk kr tr st v",
    "a e o u m n l s g d",
    "s l v a e th r n c ph",
];

/// Nucleus vowels per faction.
const NUCLEI: [&str; 5] = [
    "a e i o u ae",
    "a o u e ar",
    "i e a u ia",
    "a e o u ia ua",
    "a e i o y ae ia",
];

/// Coda consonant clusters per faction ("" = open syllable).
const CODAS: [&str; 5] = [
    " n l r s sh m",
    " n m r k",
    " k s t sk",
    " na ma la ra su",
    " n r th lis",
];

fn pick<'a>(rng: &mut FastRng, table: &'a str) -> &'a str {
    let words: Vec<&'a str> = table.split(' ').collect();
    words[rng.range_usize(0, words.len())]
}

/// Generate one name: 1–2 syllables, title-cased, ASCII letters only,
/// capped at 8 characters (a two-syllable draw that would overflow is
/// truncated to its first syllable).
pub fn generate_name(rng: &mut FastRng, faction: usize) -> String {
    let f = faction % ONSETS.len();
    let two_syllable = rng.f32() < 0.30;
    let mut out = String::with_capacity(8);
    out.push_str(pick(rng, ONSETS[f]));
    out.push_str(pick(rng, NUCLEI[f]));
    out.push_str(pick(rng, CODAS[f]));
    if two_syllable {
        out.push_str(pick(rng, ONSETS[f]));
        out.push_str(pick(rng, NUCLEI[f]));
        out.push_str(pick(rng, CODAS[f]));
    }
    if out.len() > 8 {
        out.truncate(8);
    }
    if let Some(first) = out.get_mut(0..1) {
        first.make_ascii_uppercase();
    }
    out
}

/// Roman numerals for birth-name serials — era-appropriate and unique per
/// name when a generated name collides with a living namesake. Returns ""
/// for 0, which never happens: serial counters start at 1.
pub fn roman_numeral(mut n: u32) -> String {
    const TABLE: &[(u32, &str)] = &[
        (1000, "M"),
        (900, "CM"),
        (500, "D"),
        (400, "CD"),
        (100, "C"),
        (90, "XC"),
        (50, "L"),
        (40, "XL"),
        (10, "X"),
        (9, "IX"),
        (5, "V"),
        (4, "IV"),
        (1, "I"),
    ];
    let mut out = String::new();
    for (value, symbol) in TABLE {
        while n >= *value {
            out.push_str(symbol);
            n -= value;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_deterministic_per_seed() {
        let mut a = FastRng::new(123);
        let mut b = FastRng::new(123);
        for _ in 0..64 {
            for faction in 0..5 {
                assert_eq!(
                    generate_name(&mut a, faction),
                    generate_name(&mut b, faction),
                    "same seed must generate the same name sequence"
                );
            }
        }
    }

    #[test]
    fn generated_names_are_short_titlecase_alpha() {
        let mut rng = FastRng::new(99);
        for _ in 0..256 {
            for faction in 0..5 {
                let n = generate_name(&mut rng, faction);
                assert!(
                    (2..=8).contains(&n.len()),
                    "name {n:?} out of length bounds"
                );
                assert!(
                    n.chars().all(|c| c.is_ascii_alphabetic()),
                    "name {n:?} not alphabetic"
                );
                assert!(
                    n.chars().next().unwrap().is_ascii_uppercase(),
                    "name {n:?} not title-cased"
                );
            }
        }
    }

    #[test]
    fn roman_numerals_match_expectations() {
        assert_eq!(roman_numeral(0), "");
        assert_eq!(roman_numeral(3), "III");
        assert_eq!(roman_numeral(4), "IV");
        assert_eq!(roman_numeral(14), "XIV");
        assert_eq!(roman_numeral(49), "XLIX");
    }
}

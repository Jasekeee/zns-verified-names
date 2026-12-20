//! Lookalike names.
//!
//! ZNS names are `[a-z0-9]{1,63}`, so there are no Unicode homoglyphs. The
//! confusions left are digit-for-letter swaps (`a1ice`), letter pairs that
//! render like one letter (`rn` / `m`), and one-keystroke typos (`alcie`,
//! `alice1`). A name is flagged against every other registered name that
//! shares its visual skeleton or is one edit away.

use serde::Serialize;

use crate::local::Record;

/// Shortest name the one-edit rule applies to: below this, most names are
/// one edit from many others and the warning is noise.
const MIN_LEN_FOR_EDIT_RULE: usize = 4;

/// Why two names are confusable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// Same visual skeleton (`a1ice` and `alice`, `rnike` and `mike`).
    LooksTheSame,
    /// One insertion, deletion, substitution or adjacent swap apart.
    OneEditApart,
}

/// A registered name that could be mistaken for the one looked up.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lookalike {
    /// The other name.
    pub name: String,
    /// Its address.
    pub address: String,
    /// Height of its current record.
    pub height: u32,
    /// Height of the claim that started its current ownership, when known.
    pub claimed_at: Option<u32>,
    /// Why it is confusable.
    pub reason: Reason,
}

/// Visual skeleton: characters that render alike map to one representative.
pub fn skeleton(name: &str) -> String {
    let mapped: String = name
        .chars()
        .map(|c| match c {
            '0' => 'o',
            '1' | 'i' | 'j' => 'l',
            '3' => 'e',
            '4' => 'a',
            '5' => 's',
            '6' | '8' => 'b',
            '7' => 't',
            '9' | 'q' => 'g',
            '2' => 'z',
            c => c,
        })
        .collect();
    mapped
        .replace("rn", "m")
        .replace("vv", "w")
        .replace("cl", "d")
}

/// Optimal string alignment distance, stopping early past 1.
fn within_one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let mut prev2: Vec<usize> = Vec::new();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for i in 1..=a.len() {
        let mut cur = vec![i; b.len() + 1];
        for j in 1..=b.len() {
            let cost = usize::from(a[i - 1] != b[j - 1]);
            cur[j] = (prev[j] + 1).min(cur[j - 1] + 1).min(prev[j - 1] + cost);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                cur[j] = cur[j].min(prev2[j - 2] + 1);
            }
        }
        prev2 = std::mem::replace(&mut prev, cur);
    }
    prev[b.len()] <= 1
}

/// Why `a` and `b` are confusable, if they are (and are not the same name).
pub fn confusable(a: &str, b: &str) -> Option<Reason> {
    if a == b {
        return None;
    }
    if skeleton(a) == skeleton(b) {
        return Some(Reason::LooksTheSame);
    }
    if a.len().min(b.len()) >= MIN_LEN_FOR_EDIT_RULE && within_one_edit(a, b) {
        return Some(Reason::OneEditApart);
    }
    None
}

/// Registered names confusable with `name` and bound to a different address.
///
/// Names bound to the same address are left out: confusing them sends the
/// money to the same place.
pub fn lookalikes(name: &str, address: Option<&str>, registered: &[Record]) -> Vec<Lookalike> {
    registered
        .iter()
        .filter(|r| Some(r.address.as_str()) != address)
        .filter_map(|r| {
            confusable(name, &r.name).map(|reason| Lookalike {
                name: r.name.clone(),
                address: r.address.clone(),
                height: r.height,
                claimed_at: None,
                reason,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(name: &str, address: &str, height: u32) -> Record {
        Record {
            name: name.into(),
            address: address.into(),
            txid: "00".repeat(32),
            height,
            last_action: "claim".into(),
            expires_at: "none".into(),
        }
    }

    #[test]
    fn digit_and_letter_pair_swaps_share_a_skeleton() {
        assert_eq!(confusable("a1ice", "alice"), Some(Reason::LooksTheSame));
        assert_eq!(confusable("b0b", "bob"), Some(Reason::LooksTheSame));
        assert_eq!(confusable("rnike", "mike"), Some(Reason::LooksTheSame));
        assert_eq!(
            confusable("zcashrne", "zcashme"),
            Some(Reason::LooksTheSame)
        );
        assert_eq!(confusable("alice", "alice"), None);
    }

    #[test]
    fn one_keystroke_typos_are_flagged_on_longer_names() {
        assert_eq!(confusable("alcie", "alice"), Some(Reason::OneEditApart));
        assert_eq!(confusable("alice1", "alice"), Some(Reason::OneEditApart));
        assert_eq!(
            confusable("wizsimtest9", "wizsimtest9b"),
            Some(Reason::OneEditApart)
        );
        assert_eq!(
            confusable("bob", "rob"),
            None,
            "too short for the edit rule"
        );
        assert_eq!(confusable("almatyvoter", "astanavoter"), None);
    }

    #[test]
    fn only_names_bound_elsewhere_are_reported() {
        let registered = [
            rec("alice", "utest1alice", 10),
            rec("a1ice", "utest1attacker", 20),
            rec("alicee", "utest1alice", 30),
        ];
        let found = lookalikes("alice", Some("utest1alice"), &registered);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "a1ice");
        assert_eq!(found[0].address, "utest1attacker");

        // Looking up the attacker's name warns about the original.
        let found = lookalikes("a1ice", Some("utest1attacker"), &registered);
        let names: Vec<_> = found.iter().map(|l| l.name.as_str()).collect();
        assert_eq!(names, vec!["alice"], "alicee is two edits from a1ice");
    }
}

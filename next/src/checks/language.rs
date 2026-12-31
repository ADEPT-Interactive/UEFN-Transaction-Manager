use super::{json, Problems, Value};

struct Signal {
    rule: &'static str,
    label: &'static str,
    guidance: &'static str,
    terms: &'static [&'static str],
}
include!("terms.rs");
include!("folds.rs");

fn word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

pub(super) fn timed(copy: &str) -> bool {
    let lower = copy.to_ascii_lowercase();
    if ["limited", "temporary", "expire"]
        .iter()
        .any(|s| lower.contains(s))
    {
        return true;
    }
    let bytes = lower.as_bytes();
    for (i, &b) in bytes.iter().enumerate() {
        if b.is_ascii_digit() && (i == 0 || !word(bytes[i - 1])) {
            let rest = lower[i..]
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .trim_start();
            if rest.starts_with("day") || rest.starts_with("-day") || rest.starts_with("hour") {
                return true;
            }
        }
    }
    false
}

fn standalone(input: &str, phrase: &str) -> bool {
    let b = input.as_bytes();
    input.match_indices(phrase).any(|(i, _)| {
        (i == 0 || !word(b[i - 1])) && b.get(i + phrase.len()).is_none_or(|c| !word(*c))
    })
}

fn wheel(input: &str) -> bool {
    // This is a hard rule in UTM 4.6.1, unlike the review vocabulary.
    let b = input.as_bytes();
    for (i, _) in input.match_indices(['p', 's', 'w']) {
        if i > 0 && word(b[i - 1]) {
            continue;
        }
        for phrase in [
            &["prize", "wheel"][..],
            &["spin", "the", "wheel"],
            &["wheel", "spin"],
        ] {
            let mut rest = &input[i..];
            let mut ok = true;
            for part in phrase {
                if let Some(tail) = rest.trim_start().strip_prefix(part) {
                    rest = tail
                } else {
                    ok = false;
                    break;
                }
            }
            if ok && rest.as_bytes().first().is_none_or(|c| !word(*c)) {
                return true;
            }
        }
    }
    false
}
fn ascii(c: u8) -> u8 {
    match c {
        b'0' => b'o',
        b'1' => b'i',
        b'3' => b'e',
        b'4' | b'@' => b'a',
        b'5' | b'$' => b's',
        b'7' => b't',
        other => other,
    }
}
fn folded(s: &str) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(s.len());
    for c in s.chars() {
        if c.is_ascii() {
            bytes.push(ascii(c as u8));
            continue;
        }
        let code = c as u32;
        let i = FOLDS.partition_point(|&(_, end, _)| end < code);
        match FOLDS.get(i) {
            Some(&(start, _, fold)) if code >= start => bytes.extend(fold.bytes().map(ascii)),
            _ => bytes.push(b'|'),
        }
    }
    bytes
}
fn space(c: u8) -> bool {
    matches!(c, b'.' | b'*' | b'+' | b'-' | b'_') || c.is_ascii_whitespace()
}

fn matches(input: &[u8], starts: &[usize], phrase: &str) -> bool {
    starts.iter().any(|&i| {
        let mut pos = i;
        let mut gap = false;
        for b in phrase.bytes() {
            if space(b) {
                gap = true;
                continue;
            }
            if pos != i {
                let start = pos;
                while pos < input.len() && space(input[pos]) {
                    pos += 1
                }
                if gap && pos == start {
                    return false;
                }
                gap = false;
            }
            if input.get(pos) != Some(&ascii(b)) {
                return false;
            }
            pos += 1;
        }
        input.get(pos).is_none_or(|b| !b.is_ascii_lowercase())
    })
}

pub(super) fn check(
    id: &Value,
    field: &str,
    copy: &str,
    issues: &mut Problems,
    warnings: &mut Problems,
) {
    let lower = copy.to_ascii_lowercase();
    if wheel(&lower) {
        issues.push(json!({"id":id,"field":field,"rule":"prize_wheel_restriction"}));
    }
    // Reduces work on untrusted, invalid megabyte input. Never treat a skipped
    // language check as a clean result. All valid generated fields fit in 2 KiB.
    if copy.len() > 2048 {
        warnings.push(json!({"id":id,"field":field,"rule":"language_review_skipped"}));
        return;
    }
    for term in RESTRICTED {
        if standalone(&lower, term) {
            warnings.push(
                json!({"id":id,"field":field,"rule":"restricted_monetization_term","term":term}),
            );
        }
    }
    let letters = folded(&lower);
    let starts = letters
        .iter()
        .enumerate()
        .filter(|(i, c)| !space(**c) && (*i == 0 || !letters[*i - 1].is_ascii_lowercase()))
        .map(|(i, _)| i)
        .collect::<Vec<_>>();
    for s in SIGNALS {
        if s.terms.iter().any(|term| matches(&letters, &starts, term)) {
            warnings.push(
                json!({"id":id,"field":field,"rule":s.rule,"label":s.label,"guidance":s.guidance}),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn obfuscated_terms_are_advisory_per_category() {
        for text in ["c.a.s.i.n.o + p0ker", "CÁSINO!", "ＣＡＳＩＮＯ", "loot-box"] {
            let mut issues = vec![];
            let mut warnings = vec![];
            check(
                &json!("id"),
                "description",
                text,
                &mut issues,
                &mut warnings,
            );
            assert_eq!(issues.len(), 0);
            assert_eq!(warnings.len(), 1, "{text} {warnings:?}");
            assert_eq!(warnings[0]["rule"], "moderation_gambling");
        }
        assert!(standalone("full xp.", "xp"));
        assert!(!standalone("expedition", "xp"));
        assert!(wheel("try spin the   wheel now"));
        assert!(wheel("prizewheel"));
        assert!(!wheel("surprize wheel"));
        assert!(!wheel("prize wheels"));
        assert!(timed("24hours of trial"));
        assert!(timed("10-day pass"));
        assert!(!timed("1st day of play"));
    }
}

//! Safety net between the model and the paste: a small local model may
//! paraphrase, answer the text, or add chatter. Anything that does not look
//! like a minimal edit of the input is rejected and the original is kept.

/// Longest selection we send to the model (characters).
pub const MAX_CHARS: usize = 4000;

#[derive(Debug, PartialEq)]
pub enum Verdict {
    /// The corrected text to paste (original surrounding whitespace preserved).
    Accept(String),
    /// The model found nothing to fix.
    Unchanged,
    Reject(&'static str),
}

const CHATTER: &[&str] = &[
    "here is", "here's", "here are", "sure,", "sure!", "certainly", "of course",
    "corrected text", "the corrected", "corrected version", "note:", "as an ai",
];

fn strip_think(s: &str) -> String {
    let mut out = s.to_string();
    while let (Some(a), Some(b)) = (out.find("<think>"), out.find("</think>")) {
        if b < a {
            break;
        }
        out.replace_range(a..b + "</think>".len(), "");
    }
    out
}

fn strip_wrapping(s: &str, original: &str) -> String {
    let mut t = s.trim().to_string();
    if t.starts_with("<text>") && t.ends_with("</text>") {
        t = t["<text>".len()..t.len() - "</text>".len()].trim().to_string();
    }
    let quoted = |x: &str| x.len() >= 2 && x.starts_with('"') && x.ends_with('"');
    if quoted(&t) && !quoted(original.trim()) {
        t = t[1..t.len() - 1].trim().to_string();
    }
    t
}

/// Free mode (app profile that may rewrite): only reject empty output; anything else is
/// what the user asked for.
pub fn check_free(original: &str, model_output: &str) -> Verdict {
    let orig_core = original.trim();
    if orig_core.is_empty() {
        return Verdict::Reject("nothing selected");
    }
    let core = strip_wrapping(&strip_think(model_output), orig_core);
    if core.is_empty() {
        return Verdict::Reject("empty model output");
    }
    if core == orig_core {
        return Verdict::Unchanged;
    }
    let lead = &original[..original.len() - original.trim_start().len()];
    let trail = &original[original.trim_end().len()..];
    Verdict::Accept(format!("{lead}{core}{trail}"))
}

pub fn check(original: &str, model_output: &str) -> Verdict {
    let orig_core = original.trim();
    if orig_core.is_empty() {
        return Verdict::Reject("nothing selected");
    }
    let core = strip_wrapping(&strip_think(model_output), orig_core);
    if core.is_empty() {
        return Verdict::Reject("empty model output");
    }
    if core == orig_core {
        return Verdict::Unchanged;
    }

    let lower = core.to_lowercase();
    let orig_lower = orig_core.to_lowercase();
    for c in CHATTER {
        if lower.starts_with(c) && !orig_lower.starts_with(c) {
            return Verdict::Reject("model added commentary");
        }
    }
    if core.matches('\n').count() != orig_core.matches('\n').count() {
        return Verdict::Reject("line breaks changed");
    }

    let (ol, cl) = (orig_core.chars().count(), core.chars().count());
    if ol >= 20 {
        let ratio = cl as f64 / ol as f64;
        if !(0.5..=1.6).contains(&ratio) {
            return Verdict::Reject("length changed too much");
        }
    }
    if ol >= 12 {
        let distance = 1.0 - strsim::normalized_levenshtein(orig_core, &core);
        if distance > 0.35 {
            return Verdict::Reject("rewrote too much");
        }
    }

    let lead = &original[..original.len() - original.trim_start().len()];
    let trail = &original[original.trim_end().len()..];
    Verdict::Accept(format!("{lead}{core}{trail}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_a_minimal_fix_and_keeps_whitespace() {
        let v = check("  i has a apple. ", "I have an apple.");
        assert_eq!(v, Verdict::Accept("  I have an apple. ".into()));
    }

    #[test]
    fn unchanged_when_identical() {
        assert_eq!(check("It works.", "It works."), Verdict::Unchanged);
        assert_eq!(check("It works.\n", "  It works. "), Verdict::Unchanged);
    }

    #[test]
    fn rejects_chatter() {
        let v = check("i has a apple.", "Here is the corrected text: I have an apple.");
        assert_eq!(v, Verdict::Reject("model added commentary"));
    }

    #[test]
    fn rejects_rewrites() {
        let v = check(
            "The report is due on friday and we is late.",
            "Our quarterly deliverable deadline arrives Friday, so unfortunately we are behind schedule.",
        );
        assert!(matches!(v, Verdict::Reject(_)));
    }

    #[test]
    fn rejects_changed_line_breaks() {
        let v = check("line one\nline two is bad", "line one line two is bad.");
        assert_eq!(v, Verdict::Reject("line breaks changed"));
    }

    #[test]
    fn strips_think_blocks_tags_and_quotes() {
        let v = check("he go home.", "<think>hmm</think>\n\"He goes home.\"");
        assert_eq!(v, Verdict::Accept("He goes home.".into()));
        let v = check("he go home.", "<text>He goes home.</text>");
        assert_eq!(v, Verdict::Accept("He goes home.".into()));
    }

    #[test]
    fn rejects_empty() {
        assert!(matches!(check("hello", "  "), Verdict::Reject(_)));
        assert!(matches!(check("   ", "x"), Verdict::Reject(_)));
    }
}

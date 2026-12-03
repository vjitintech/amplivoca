//! T28: until the first payment is held, phone numbers, email/UPI ids and chat-app links
//! in Deal Room messages are hidden. This keeps both sides protected by escrow and the
//! dispute process instead of being moved to private payments.

pub const HIDDEN: &str = "[contact hidden until the first payment is held]";

fn is_link(tok: &str) -> bool {
    let t = tok.to_lowercase();
    [
        "wa.me/",
        "whatsapp.com",
        "t.me/",
        "telegram.me",
        "chat.whatsapp",
    ]
    .iter()
    .any(|p| t.contains(p))
}

fn is_email_or_upi(tok: &str) -> bool {
    let t = tok.trim_matches(|c: char| !c.is_alphanumeric());
    match t.find('@') {
        Some(i) if i > 0 && i + 1 < t.len() => {
            t[..i].chars().any(|c| c.is_alphanumeric())
                && t[i + 1..]
                    .chars()
                    .all(|c| c.is_alphanumeric() || c == '.' || c == '-' || c == '_')
        }
        _ => false,
    }
}

/// Masks phone numbers (10–13 digits, separators allowed) in a piece of text.
fn mask_phones(s: &str) -> (String, bool) {
    let chars: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let mut hit = false;
    while i < chars.len() {
        if chars[i].is_ascii_digit()
            || (chars[i] == '+' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit())
        {
            let start = i;
            let mut j = i;
            let mut digits = 0;
            let mut last_digit = i;
            while j < chars.len() && (chars[j].is_ascii_digit() || " -+().".contains(chars[j])) {
                if chars[j].is_ascii_digit() {
                    digits += 1;
                    last_digit = j;
                }
                if digits > 13 {
                    break;
                }
                j += 1;
            }
            if (10..=13).contains(&digits) {
                out.push_str(HIDDEN);
                hit = true;
                i = last_digit + 1;
                continue;
            }
            out.extend(&chars[start..=last_digit.max(start)]);
            i = last_digit.max(start) + 1;
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    (out, hit)
}

/// Returns the masked text and whether anything was hidden.
pub fn mask(text: &str) -> (String, bool) {
    let mut hit = false;
    let words: Vec<String> = text
        .split(' ')
        .map(|w| {
            if is_link(w) || is_email_or_upi(w) {
                hit = true;
                HIDDEN.to_string()
            } else {
                w.to_string()
            }
        })
        .collect();
    let (out, p) = mask_phones(&words.join(" "));
    (out, hit || p)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hides_contacts_keeps_normal_text() {
        let (m, h) = mask("Call me on 98765 43210 or +91-98765-43210");
        assert!(
            h && !m.contains("98765") && m.matches(HIDDEN).count() == 2,
            "{m}"
        );
        let (m, h) = mask("mail kiran@gmail.com or pay kiran@okicici");
        assert!(h && !m.contains("gmail") && !m.contains("okicici"), "{m}");
        let (m, h) = mask("ping https://wa.me/919876543210");
        assert!(h && !m.contains("wa.me"), "{m}");
        let (m, h) =
            mask("2 reels by 15/12/2026, budget ₹18,000, follow @kiran_reviews, 3 stories");
        assert!(
            !h && m.contains("@kiran_reviews") && m.contains("15/12/2026") && m.contains("18,000"),
            "{m}"
        );
    }
}

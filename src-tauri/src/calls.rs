//! Quick calls: hand a number (or a Teams address) to the app registered for the scheme.
//! There is no public API to read the phone's calls: we only *start* calls, never fake any.

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

/// Keep a leading `+` and digits; drop spaces, dots, dashes and parentheses.
pub fn normalize_number(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    let plus = trimmed.starts_with('+');
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    let allowed = trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || " +.-()/".contains(c));
    if !allowed || digits.len() < 3 || digits.len() > 17 {
        return None;
    }
    Some(if plus { format!("+{digits}") } else { digits })
}

fn is_email(s: &str) -> bool {
    let s = s.trim();
    s.len() <= 254
        && s.split_once('@').is_some_and(|(user, domain)| {
            !user.is_empty()
                && domain.contains('.')
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "@._%+-".contains(c))
        })
}

pub fn build_uri(method: &str, target: &str) -> Result<String, String> {
    match method {
        "tel" => normalize_number(target)
            .map(|n| format!("tel:{n}"))
            .ok_or_else(|| "invalid number".into()),
        // "4:" marks a phone (PSTN) number for Teams; an e-mail address calls a Teams user.
        "teams" if is_email(target) => Ok(format!("msteams:/l/call/0/0?users={}", target.trim())),
        "teams" => normalize_number(target)
            .map(|n| format!("msteams:/l/call/0/0?users=4:{n}"))
            .ok_or_else(|| "invalid number".into()),
        // WhatsApp wants the international number without "+": this opens the chat, from
        // which the call button is one click away (there is no documented call URI).
        "whatsapp" => normalize_number(target)
            .map(|n| format!("whatsapp://send?phone={}", n.trim_start_matches('+')))
            .ok_or_else(|| "invalid number".into()),
        _ => Err("unknown method".into()),
    }
}

#[tauri::command]
pub fn quick_call(app: AppHandle, method: String, target: String) -> Result<(), String> {
    let uri = build_uri(&method, &target)?;
    app.opener()
        .open_url(uri, None::<&str>)
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_numbers() {
        assert_eq!(
            normalize_number("+33 6 12 34 56 78").as_deref(),
            Some("+33612345678")
        );
        assert_eq!(
            normalize_number("06.12.34.56.78").as_deref(),
            Some("0612345678")
        );
        assert_eq!(
            normalize_number("(555) 010-9999").as_deref(),
            Some("5550109999")
        );
        assert_eq!(normalize_number("12"), None);
        assert_eq!(normalize_number("06 12 34 56 78; rm -rf"), None);
        assert_eq!(normalize_number("javascript:alert(1)"), None);
    }

    #[test]
    fn builds_uris() {
        assert_eq!(
            build_uri("tel", "+33 6 12 34 56 78").unwrap(),
            "tel:+33612345678"
        );
        assert_eq!(
            build_uri("teams", "+33612345678").unwrap(),
            "msteams:/l/call/0/0?users=4:+33612345678"
        );
        assert_eq!(
            build_uri("teams", "adam@example.com").unwrap(),
            "msteams:/l/call/0/0?users=adam@example.com"
        );
        assert_eq!(
            build_uri("whatsapp", "+33 6 12 34 56 78").unwrap(),
            "whatsapp://send?phone=33612345678"
        );
        assert!(build_uri("skype", "+3361234").is_err());
        assert!(build_uri("teams", "a@b").is_err());
        assert!(build_uri("teams", "x@y.com&evil=1").is_err());
    }
}

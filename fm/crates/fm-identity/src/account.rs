//! What a sign-in name and a password must be. The server decides by it, the app says so at the field beforehand.
pub const PASSWORD_MIN: usize = 10;
pub const PASSWORD_MAX: usize = 200;

/// Sign-in names are compared in lower case without surrounding spaces.
pub fn clean_handle(handle: &str) -> Option<String> {
    let h = handle.trim().to_lowercase();
    let ok = (3..=40).contains(&h.chars().count()) && h.chars().all(|c| c.is_alphanumeric() || matches!(c, '.' | '_' | '-' | '@' | '+'));
    ok.then_some(h)
}

pub fn password_fits(password: &str) -> bool {
    (PASSWORD_MIN..=PASSWORD_MAX).contains(&password.chars().count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_is_cleaned_or_refused() {
        assert_eq!(clean_handle("  Anna.Muster "), Some("anna.muster".into()));
        for bad in ["ab", "a b c", "<script>", "Anna!", "x".repeat(41).as_str(), ""] {
            assert_eq!(clean_handle(bad), None, "{bad}");
        }
    }

    #[test]
    fn a_password_is_counted_in_letters() {
        assert!(password_fits("üüüüüüüüüü"));
        assert!(!password_fits("üüüüüüüüü"));
        assert!(!password_fits(&"x".repeat(201)));
    }
}

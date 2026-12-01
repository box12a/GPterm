//! Cross-platform Terminal User Interface frontend for GPterm.
//!
//! Renders `gpterm-core` state using official MotoGP colors and adaptive image
//! rendering while keeping all domain logic strictly decoupled inside `gpterm-core`.

/// Returns the display title of the terminal application.
pub fn app_title() -> &'static str {
    "GPterm"
}

#[cfg(test)]
mod tests {
    use super::app_title;

    #[test]
    fn returns_gpterm_title() {
        assert_eq!(app_title(), "GPterm");
    }
}

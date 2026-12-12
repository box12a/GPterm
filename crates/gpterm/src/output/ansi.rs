//! TrueColor 24-bit ANSI styling helpers backed by official MotoGP [`OfficialColorPair`]s.

use gpterm_core::{LiveSessionState, OfficialColorPair};

const RESET: &str = "\x1b[0m";
const BOLD: &str = "\x1b[1m";
const DIM: &str = "\x1b[2m";

/// Renders a solid official MotoGP color badge (`background` + contrasting `foreground`).
pub fn paint_badge(text: &str, color: Option<OfficialColorPair>, enabled: bool) -> String {
    if !enabled {
        return text.to_owned();
    }
    match color {
        Some(pair) => format!(
            "\x1b[48;2;{};{};{};38;2;{};{};{};1m {text} {RESET}",
            pair.background.r,
            pair.background.g,
            pair.background.b,
            pair.foreground.r,
            pair.foreground.g,
            pair.foreground.b,
        ),
        None => text.to_owned(),
    }
}

/// Renders a colored 2-cell MotoGP team swatch followed by the plain label.
pub fn paint_swatch_label(label: &str, color: Option<OfficialColorPair>, enabled: bool) -> String {
    if !enabled {
        return label.to_owned();
    }
    match color {
        Some(pair) => format!(
            "\x1b[48;2;{};{};{}m  {RESET} {label}",
            pair.background.r, pair.background.g, pair.background.b
        ),
        None => label.to_owned(),
    }
}

/// Renders bold text when ANSI colors are enabled.
pub fn bold(text: &str, enabled: bool) -> String {
    if enabled {
        format!("{BOLD}{text}{RESET}")
    } else {
        text.to_owned()
    }
}

/// Renders dimmed metadata text when ANSI colors are enabled.
pub fn dim(text: &str, enabled: bool) -> String {
    if enabled {
        format!("{DIM}{text}{RESET}")
    } else {
        text.to_owned()
    }
}

/// Renders a prominent red `LIVE` badge or subdued `FINISHED` badge.
pub fn live_badge(text: &str, is_live: bool, enabled: bool) -> String {
    let state = if is_live {
        LiveSessionState::Live
    } else {
        LiveSessionState::Finished
    };
    live_state_badge(text, state, enabled)
}

/// Renders an ANSI status pill matching the exact [`LiveSessionState`]
/// (`Live`, `RedFlag`, `Interrupted`, `Delayed`, or `Finished`).
pub fn live_state_badge(text: &str, state: LiveSessionState, enabled: bool) -> String {
    if !enabled {
        return format!("[{text}]");
    }
    match state {
        LiveSessionState::Live => {
            format!("\x1b[48;2;34;197;94;38;2;24;24;24;1m {text} {RESET}")
        }
        LiveSessionState::RedFlag => {
            format!("\x1b[48;2;225;6;0;38;2;255;255;255;1m {text} {RESET}")
        }
        LiveSessionState::Interrupted | LiveSessionState::Delayed => {
            format!("\x1b[48;2;245;158;11;38;2;24;24;24;1m {text} {RESET}")
        }
        LiveSessionState::Finished => {
            format!("\x1b[48;2;70;70;70;38;2;235;235;235m {text} {RESET}")
        }
    }
}

/// Computes the visible character width of a string while stripping ANSI CSI escape sequences.
pub fn visible_width(input: &str) -> usize {
    let mut width = 0_usize;
    let mut chars = input.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\x1b' && chars.peek() == Some(&'[') {
            chars.next();
            for c in chars.by_ref() {
                if ('@'..='~').contains(&c) {
                    break;
                }
            }
            continue;
        }
        // Regional indicator flag pairs occupy ~2 cells in most terminals; count each char as 1 cell (pair = 2).
        width += 1;
    }
    width
}

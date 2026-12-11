//! Keyboard-first input mapping for `gpterm-tui`.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::app::Tab;

/// Semantic user command produced from a terminal [`KeyEvent`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TuiCommand {
    /// Exit the TUI cleanly.
    Quit,
    /// Switch directly to a top-level tab (`1`–`5`).
    SelectTab(Tab),
    /// Cycle to the next top-level tab (`Tab`).
    NextTab,
    /// Cycle to the previous top-level tab (`Shift+Tab` / `BackTab`).
    PrevTab,
    /// Move selection cursor up (`↑` / `k`).
    MoveUp,
    /// Move selection cursor down (`↓` / `j`).
    MoveDown,
    /// Jump to first item (`Home` / `g`).
    MoveTop,
    /// Jump to last item (`End` / `G`).
    MoveBottom,
    /// Scroll the `Details & Visuals` panel up (`PageUp` / `K` / `Shift+↑`).
    ScrollDetailsUp,
    /// Scroll the `Details & Visuals` panel down (`PageDown` / `J` / `Shift+↓`).
    ScrollDetailsDown,
    /// Switch to the previous sub-tab (`←` / `h`).
    PrevSubTab,
    /// Switch to the next sub-tab (`→` / `l`).
    NextSubTab,
    /// Open or drill down into the highlighted item (`Enter`).
    Enter,
    /// Navigate back one level (`Esc` / `Backspace`).
    Back,
    /// Switch to the older season (`[`).
    PrevSeason,
    /// Switch to the newer season (`]`).
    NextSeason,
    /// Cycle championship category (`c`).
    CycleCategory,
    /// Toggle official pre/post-season tests on the Calendar tab (`t`).
    ToggleTests,
    /// Trigger an immediate data refresh (`r`).
    Refresh,
    /// Toggle live timing auto-refresh (`Space`).
    ToggleAutoRefresh,
    /// Switch UI language between English and French (`L`).
    ToggleLocale,
    /// Toggle the keyboard shortcuts help overlay (`?`).
    ToggleHelp,
    /// Toggle the zoomed fullscreen circuit map popup (`z`).
    ToggleCircuitZoom,
    /// Open the active HD visual (rider portrait, team photo, or circuit map) in the OS viewer (`o`).
    OpenVisualExternally,
    /// Toggle Developer Mode request trace drawer (`D`).
    ToggleDevMode,
    /// Force a full screen redraw (`Ctrl+L`).
    ForceRedraw,
}

/// Translates a Crossterm [`KeyEvent`] into an optional [`TuiCommand`].
///
/// Ignores key release events (important on Windows / Kitty keyboard protocol) so each
/// physical key press triggers at most once.
pub fn map_key_event(
    event: KeyEvent,
    help_open: bool,
    circuit_zoom_open: bool,
) -> Option<TuiCommand> {
    if event.kind == KeyEventKind::Release {
        return None;
    }

    if event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char('c') {
        return Some(TuiCommand::Quit);
    }
    if event.modifiers.contains(KeyModifiers::CONTROL) && event.code == KeyCode::Char('l') {
        return Some(TuiCommand::ForceRedraw);
    }

    if help_open {
        return match event.code {
            KeyCode::Char('?' | 'q') | KeyCode::Esc => Some(TuiCommand::ToggleHelp),
            _ => None,
        };
    }

    if circuit_zoom_open {
        return match event.code {
            KeyCode::Char('z' | 'q') | KeyCode::Esc => Some(TuiCommand::ToggleCircuitZoom),
            KeyCode::Char('o') => Some(TuiCommand::OpenVisualExternally),
            _ => None,
        };
    }

    match event.code {
        KeyCode::Char('q') => Some(TuiCommand::Quit),
        KeyCode::Char('1') => Some(TuiCommand::SelectTab(Tab::Live)),
        KeyCode::Char('2') => Some(TuiCommand::SelectTab(Tab::Standings)),
        KeyCode::Char('3') => Some(TuiCommand::SelectTab(Tab::Calendar)),
        KeyCode::Char('4') => Some(TuiCommand::SelectTab(Tab::Riders)),
        KeyCode::Char('5') => Some(TuiCommand::SelectTab(Tab::Teams)),
        KeyCode::Tab => Some(TuiCommand::NextTab),
        KeyCode::BackTab => Some(TuiCommand::PrevTab),
        KeyCode::Up if event.modifiers.contains(KeyModifiers::SHIFT) => {
            Some(TuiCommand::ScrollDetailsUp)
        }
        KeyCode::Down if event.modifiers.contains(KeyModifiers::SHIFT) => {
            Some(TuiCommand::ScrollDetailsDown)
        }
        KeyCode::PageUp | KeyCode::Char('K') => Some(TuiCommand::ScrollDetailsUp),
        KeyCode::PageDown | KeyCode::Char('J') => Some(TuiCommand::ScrollDetailsDown),
        KeyCode::Up | KeyCode::Char('k') => Some(TuiCommand::MoveUp),
        KeyCode::Down | KeyCode::Char('j') => Some(TuiCommand::MoveDown),
        KeyCode::Home | KeyCode::Char('g') => Some(TuiCommand::MoveTop),
        KeyCode::End | KeyCode::Char('G') => Some(TuiCommand::MoveBottom),
        KeyCode::Left | KeyCode::Char('h') => Some(TuiCommand::PrevSubTab),
        KeyCode::Right | KeyCode::Char('l') => Some(TuiCommand::NextSubTab),
        KeyCode::Enter => Some(TuiCommand::Enter),
        KeyCode::Esc | KeyCode::Backspace => Some(TuiCommand::Back),
        KeyCode::Char('[') => Some(TuiCommand::PrevSeason),
        KeyCode::Char(']') => Some(TuiCommand::NextSeason),
        KeyCode::Char('c') => Some(TuiCommand::CycleCategory),
        KeyCode::Char('t') => Some(TuiCommand::ToggleTests),
        KeyCode::Char('r') => Some(TuiCommand::Refresh),
        KeyCode::Char(' ') => Some(TuiCommand::ToggleAutoRefresh),
        KeyCode::Char('L') => Some(TuiCommand::ToggleLocale),
        KeyCode::Char('z') => Some(TuiCommand::ToggleCircuitZoom),
        KeyCode::Char('o') => Some(TuiCommand::OpenVisualExternally),
        KeyCode::Char('D') => Some(TuiCommand::ToggleDevMode),
        KeyCode::Char('?') => Some(TuiCommand::ToggleHelp),
        _ => None,
    }
}

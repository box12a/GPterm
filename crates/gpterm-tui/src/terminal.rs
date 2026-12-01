//! Crossterm terminal lifecycle management with RAII cleanup and panic safety.
//!
//! Intentionally leaves mouse capture disabled by default so native terminal text
//! selection and copy-paste continue working seamlessly.

use std::io::{self, Stdout};
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::execute;
use crossterm::terminal::{
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use ratatui::Terminal;
use ratatui::backend::CrosstermBackend;

use crate::error::TuiResult;

/// Global guard tracking whether the process currently owns an active alternate screen.
static TERMINAL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Owns the configured Ratatui terminal and restores normal terminal state on [`Drop`].
pub struct TerminalGuard {
    terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalGuard {
    /// Installs a panic hook, enters Crossterm raw mode and alternate screen (without
    /// enabling mouse capture), and returns an initialized Ratatui [`Terminal`].
    pub fn enter() -> TuiResult<Self> {
        install_panic_hook();
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(err) = execute!(stdout, EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(err.into());
        }
        TERMINAL_ACTIVE.store(true, Ordering::SeqCst);

        let backend = CrosstermBackend::new(stdout);
        let mut terminal = match Terminal::new(backend) {
            Ok(term) => term,
            Err(err) => {
                restore_terminal_best_effort();
                return Err(err.into());
            }
        };
        if let Err(err) = terminal.hide_cursor() {
            restore_terminal_best_effort();
            return Err(err.into());
        }
        if let Err(err) = terminal.clear() {
            restore_terminal_best_effort();
            return Err(err.into());
        }

        Ok(Self { terminal })
    }

    /// Returns a mutable reference to the underlying Ratatui [`Terminal`].
    pub const fn terminal_mut(&mut self) -> &mut Terminal<CrosstermBackend<Stdout>> {
        &mut self.terminal
    }
}

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = self.terminal.show_cursor();
        restore_terminal_best_effort();
    }
}

/// Best-effort restoration of normal terminal mode (safe to call from `Drop` or panic hooks).
pub fn restore_terminal_best_effort() {
    if TERMINAL_ACTIVE.swap(false, Ordering::SeqCst) {
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        let _ = execute!(stdout, LeaveAlternateScreen);
    }
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        restore_terminal_best_effort();
        previous(panic_info);
    }));
}

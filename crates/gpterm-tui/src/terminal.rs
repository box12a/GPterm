//! Crossterm terminal lifecycle management with RAII cleanup, panic safety, and a
//! flag-safe Ratatui backend that prevents Regional Indicator emoji ghost glyphs on scroll
//! without full-screen flashing.
//!
//! Intentionally leaves mouse capture disabled by default so native terminal text
//! selection and copy-paste continue working seamlessly.

use std::collections::BTreeSet;
use std::io::{self, Stdout, Write};
use std::sync::atomic::{AtomicBool, Ordering};

use crossterm::cursor::MoveTo;
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::style::{Attribute, SetAttribute};
use crossterm::terminal::{
    BeginSynchronizedUpdate, Clear as TermClear, ClearType as TermClearType, EndSynchronizedUpdate,
    EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode,
};
use crossterm::{execute, queue};
use ratatui::backend::{Backend, ClearType, CrosstermBackend, WindowSize};
use ratatui::buffer::Cell;
use ratatui::layout::{Position, Size};
use ratatui::text::Span;
use ratatui::{Frame, Terminal};

use crate::error::TuiResult;

/// Global guard tracking whether the process currently owns an active alternate screen.
static TERMINAL_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Global guard tracking whether mouse capture was enabled on the terminal.
static MOUSE_CAPTURE_ACTIVE: AtomicBool = AtomicBool::new(false);

/// OS mouse pointer shape requested via the standard OSC 22 escape sequence
/// (`\x1b]22;<shape>\x1b\\`).
///
/// Supported natively by Kitty, Ghostty, Foot, and `XTerm`; safely ignored without artifacts by
/// terminals that do not yet implement OSC 22 (such as COSMIC Terminal).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PointerShape {
    /// Standard arrow cursor (`default`).
    #[default]
    Default,
    /// Pointing hand cursor (`pointer`) over clickable controls and rows.
    Pointer,
}

impl PointerShape {
    /// Returns the OSC 22 escape sequence bytes for this pointer shape.
    #[must_use]
    pub const fn osc22_bytes(self) -> &'static [u8] {
        match self {
            Self::Default => b"\x1b]22;default\x1b\\",
            Self::Pointer => b"\x1b]22;pointer\x1b\\",
        }
    }
}

/// OSC 22 sequence restoring the terminal emulator's native default mouse cursor on exit.
const OSC22_RESET: &[u8] = b"\x1b]22;\x1b\\";

/// Builds the standard OSC 52 escape sequence (`\x1b]52;c;<base64>\x1b\\`) to copy `text`
/// directly into the terminal emulator's system clipboard (supported natively by Rio, Kitty,
/// Ghostty, `WezTerm`, Foot, `iTerm2`, and Alacritty).
#[must_use]
pub fn osc52_clipboard_bytes(text: &str) -> Vec<u8> {
    let encoded = encode_base64(text.as_bytes());
    let mut out = Vec::with_capacity(encoded.len() + 10);
    out.extend_from_slice(b"\x1b]52;c;");
    out.extend_from_slice(encoded.as_bytes());
    out.extend_from_slice(b"\x1b\\");
    out
}

fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        let triple = (u32::from(b0) << 16) | (u32::from(b1) << 8) | u32::from(b2);
        out.push(char::from(TABLE[((triple >> 18) & 0x3F) as usize]));
        out.push(char::from(TABLE[((triple >> 12) & 0x3F) as usize]));
        if chunk.len() > 1 {
            out.push(char::from(TABLE[((triple >> 6) & 0x3F) as usize]));
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(char::from(TABLE[(triple & 0x3F) as usize]));
        } else {
            out.push('=');
        }
    }
    out
}

#[derive(Clone, Default)]
struct ShadowCell {
    cell: Cell,
    skip: bool,
    is_graphics: bool,
}

/// Ratatui [`Backend`] wrapper around [`CrosstermBackend`] that prevents leftover ghost
/// Regional Indicator glyphs (`U+1F1E6..U+1F1FF`) when scrolling tables or panels containing
/// Unicode flag emojis (`🇫🇷`, `🇪🇸`, `🇮🇹`) without issuing a full-screen `\x1b[2J` flash.
///
/// Tracks a lightweight shadow grid of the terminal screen. Whenever a frame updates a row `y`
/// that previously contained (or newly receives) a Regional Indicator flag emoji, only that
/// row is atomically wiped with `Clear(CurrentLine)` (`\x1b[2K`) and repainted from column 0
/// inside DEC Private Mode 2026 (`BeginSynchronizedUpdate` / `EndSynchronizedUpdate`).
/// Rows without flag emojis — and any row/frame carrying native terminal graphics protocols
/// (`Kitty`, `Sixel`, `iTerm2`) — continue using pure incremental diffs so pixel graphics are
/// never sliced or re-transmitted.
pub struct FlagSafeBackend<W: Write> {
    inner: CrosstermBackend<W>,
    rows: Vec<Vec<ShadowCell>>,
    fixed_size: Option<Size>,
    just_cleared: bool,
    has_pixel_overlay: bool,
}

impl<W: Write> FlagSafeBackend<W> {
    /// Creates a new [`FlagSafeBackend`] wrapping `writer`.
    #[must_use]
    pub const fn new(writer: W) -> Self {
        Self {
            inner: CrosstermBackend::new(writer),
            rows: Vec::new(),
            fixed_size: None,
            just_cleared: false,
            has_pixel_overlay: false,
        }
    }

    /// Creates a [`FlagSafeBackend`] reporting a deterministic fixed terminal [`Size`]
    /// (useful for headless ANSI escape sequence tests).
    #[must_use]
    pub const fn with_fixed_size(writer: W, size: Size) -> Self {
        Self {
            inner: CrosstermBackend::new(writer),
            rows: Vec::new(),
            fixed_size: Some(size),
            just_cleared: false,
            has_pixel_overlay: false,
        }
    }

    fn ensure_grid(&mut self, min_w: usize, min_h: usize) {
        if self.rows.len() < min_h {
            self.rows
                .resize_with(min_h, || vec![ShadowCell::default(); min_w]);
        }
        for row in &mut self.rows {
            if row.len() < min_w {
                row.resize(min_w, ShadowCell::default());
            }
        }
    }

    fn apply_update(&mut self, x: usize, y: usize, cell: Cell) {
        if cell_has_graphics_sequence(&cell) {
            if cell_starts_pixel_overlay(&cell) {
                self.has_pixel_overlay = true;
            }
            let row = &mut self.rows[y];
            if x < row.len() {
                row[x].cell.reset();
                row[x].skip = false;
                row[x].is_graphics = true;
            }
            return;
        }

        let width = Span::raw(cell.symbol()).width();
        let row = &mut self.rows[y];
        if x < row.len() {
            row[x].cell = cell;
            row[x].skip = false;
            row[x].is_graphics = false;
        }
        if width > 1 {
            for dx in 1..width {
                if x + dx < row.len() {
                    row[x + dx].cell.reset();
                    row[x + dx].skip = true;
                    row[x + dx].is_graphics = false;
                }
            }
        } else if x + 1 < row.len() && row[x + 1].skip {
            row[x + 1].cell.reset();
            row[x + 1].skip = false;
            row[x + 1].is_graphics = false;
        }
    }
}

impl<W: Write> Write for FlagSafeBackend<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.inner.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        Write::flush(&mut self.inner)
    }
}

fn cell_has_graphics_sequence(cell: &Cell) -> bool {
    let sym = cell.symbol();
    sym.contains('\x1b') || sym.contains('\u{10EEEE}')
}

fn cell_starts_pixel_overlay(cell: &Cell) -> bool {
    let sym = cell.symbol();
    sym.contains("\x1bP") || sym.contains("\x1b]1337")
}

fn cell_has_regional_indicator(cell: &Cell) -> bool {
    cell.symbol()
        .chars()
        .any(|c| matches!(c, '\u{1F1E6}'..='\u{1F1FF}'))
}

fn row_has_regional_indicator(row: &[ShadowCell]) -> bool {
    row.iter()
        .any(|entry| !entry.skip && !entry.is_graphics && cell_has_regional_indicator(&entry.cell))
}

fn row_has_graphics(row: &[ShadowCell]) -> bool {
    row.iter().any(|entry| entry.is_graphics)
}

impl<W: Write> Backend for FlagSafeBackend<W> {
    type Error = io::Error;

    fn draw<'a, I>(&mut self, content: I) -> io::Result<()>
    where
        I: Iterator<Item = (u16, u16, &'a Cell)>,
    {
        let updates: Vec<(u16, u16, Cell)> =
            content.map(|(x, y, cell)| (x, y, cell.clone())).collect();
        if updates.is_empty() {
            return Ok(());
        }

        let max_x = updates
            .iter()
            .map(|(x, _, c)| {
                let w = if cell_has_graphics_sequence(c) {
                    1
                } else {
                    Span::raw(c.symbol()).width().max(1)
                };
                usize::from(*x) + w
            })
            .max()
            .unwrap_or(0);
        let max_y = updates
            .iter()
            .map(|(_, y, _)| usize::from(*y) + 1)
            .max()
            .unwrap_or(0);
        self.ensure_grid(max_x, max_y);

        let was_just_cleared = self.just_cleared;
        self.just_cleared = false;

        let incoming_pixel_overlay = updates.iter().any(|(_, _, c)| cell_starts_pixel_overlay(c));
        let pixel_overlay_active = self.has_pixel_overlay || incoming_pixel_overlay;

        // Identify rows that had a flag emoji before OR receive a flag emoji now,
        // skipping any row/frame carrying native Kitty/Sixel/iTerm2 pixel graphics.
        let mut dirty_flag_rows = BTreeSet::new();
        if !was_just_cleared && !pixel_overlay_active {
            for &(_, y, ref cell) in &updates {
                if dirty_flag_rows.contains(&y) {
                    continue;
                }
                let row = &self.rows[usize::from(y)];
                if row_has_graphics(row)
                    || updates
                        .iter()
                        .any(|(_, uy, uc)| *uy == y && cell_has_graphics_sequence(uc))
                {
                    continue;
                }
                if row_has_regional_indicator(row) || cell_has_regional_indicator(cell) {
                    dirty_flag_rows.insert(y);
                }
            }
        }

        for &(x, y, ref cell) in &updates {
            self.apply_update(usize::from(x), usize::from(y), cell.clone());
        }

        queue!(self.inner, BeginSynchronizedUpdate)?;
        if dirty_flag_rows.is_empty() {
            let res = self.inner.draw(updates.iter().map(|(x, y, c)| (*x, *y, c)));
            let _ = queue!(self.inner, EndSynchronizedUpdate);
            return res;
        }

        for &y in &dirty_flag_rows {
            queue!(
                self.inner,
                SetAttribute(Attribute::Reset),
                MoveTo(0, y),
                TermClear(TermClearType::CurrentLine)
            )?;
            let row = &self.rows[usize::from(y)];
            let row_cells = row.iter().enumerate().filter_map(|(x, entry)| {
                if entry.skip {
                    None
                } else {
                    u16::try_from(x).ok().map(|x_u16| (x_u16, y, &entry.cell))
                }
            });
            self.inner.draw(row_cells)?;
        }

        let clean_updates = updates
            .iter()
            .filter(|(_, y, _)| !dirty_flag_rows.contains(y))
            .map(|(x, y, c)| (*x, *y, c));
        let res = self.inner.draw(clean_updates);
        let _ = queue!(self.inner, EndSynchronizedUpdate);
        res
    }

    fn append_lines(&mut self, n: u16) -> io::Result<()> {
        self.inner.append_lines(n)
    }

    fn hide_cursor(&mut self) -> io::Result<()> {
        self.inner.hide_cursor()
    }

    fn show_cursor(&mut self) -> io::Result<()> {
        self.inner.show_cursor()
    }

    fn get_cursor_position(&mut self) -> io::Result<Position> {
        self.inner.get_cursor_position()
    }

    fn set_cursor_position<P: Into<Position>>(&mut self, position: P) -> io::Result<()> {
        self.inner.set_cursor_position(position)
    }

    fn clear(&mut self) -> io::Result<()> {
        self.rows.clear();
        self.just_cleared = true;
        self.has_pixel_overlay = false;
        self.inner.clear()
    }

    fn clear_region(&mut self, clear_type: ClearType) -> io::Result<()> {
        if matches!(clear_type, ClearType::All) {
            self.rows.clear();
            self.just_cleared = true;
            self.has_pixel_overlay = false;
        }
        self.inner.clear_region(clear_type)
    }

    fn size(&self) -> io::Result<Size> {
        match self.fixed_size {
            Some(sz) => Ok(sz),
            None => self.inner.size(),
        }
    }

    fn window_size(&mut self) -> io::Result<WindowSize> {
        self.inner.window_size()
    }

    fn flush(&mut self) -> io::Result<()> {
        Backend::flush(&mut self.inner)
    }
}

/// Owns the configured Ratatui terminal and restores normal terminal state on [`Drop`].
pub struct TerminalGuard {
    terminal: Terminal<FlagSafeBackend<Stdout>>,
    last_pointer_shape: Option<PointerShape>,
}

impl TerminalGuard {
    /// Installs a panic hook, enters Crossterm raw mode and alternate screen with mouse
    /// capture enabled by default, and returns an initialized Ratatui [`Terminal`].
    pub fn enter() -> TuiResult<Self> {
        Self::enter_with_mouse(true)
    }

    /// Installs a panic hook, enters Crossterm raw mode and alternate screen (optionally
    /// enabling Crossterm mouse click/scroll capture and OSC 22 pointer shape updates),
    /// and returns an initialized [`Terminal`].
    pub fn enter_with_mouse(enable_mouse: bool) -> TuiResult<Self> {
        install_panic_hook();
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        let enter_res = if enable_mouse {
            execute!(stdout, EnterAlternateScreen, EnableMouseCapture)
                .and_then(|()| stdout.write_all(PointerShape::Default.osc22_bytes()))
                .and_then(|()| stdout.flush())
        } else {
            execute!(stdout, EnterAlternateScreen)
        };
        if let Err(err) = enter_res {
            let _ = disable_raw_mode();
            return Err(err.into());
        }
        TERMINAL_ACTIVE.store(true, Ordering::SeqCst);
        MOUSE_CAPTURE_ACTIVE.store(enable_mouse, Ordering::SeqCst);

        let backend = FlagSafeBackend::new(stdout);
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

        Ok(Self {
            terminal,
            last_pointer_shape: enable_mouse.then_some(PointerShape::Default),
        })
    }

    /// Updates the OS mouse pointer shape via OSC 22 only when `shape` actually changed.
    pub fn set_pointer_shape(&mut self, shape: PointerShape) -> TuiResult<()> {
        if self.last_pointer_shape == Some(shape) {
            return Ok(());
        }
        let backend = self.terminal.backend_mut();
        backend.write_all(shape.osc22_bytes())?;
        Write::flush(backend)?;
        self.last_pointer_shape = Some(shape);
        Ok(())
    }

    /// Dynamically enables or disables Crossterm mouse capture (e.g., when the user presses `m`
    /// to switch temporarily to native terminal text selection).
    pub fn set_mouse_capture(&mut self, enabled: bool) -> TuiResult<()> {
        let prev = MOUSE_CAPTURE_ACTIVE.swap(enabled, Ordering::SeqCst);
        if prev == enabled {
            return Ok(());
        }
        let backend = self.terminal.backend_mut();
        if enabled {
            execute!(backend, EnableMouseCapture)?;
            backend.write_all(PointerShape::Default.osc22_bytes())?;
            Write::flush(backend)?;
            self.last_pointer_shape = Some(PointerShape::Default);
        } else {
            backend.write_all(OSC22_RESET)?;
            execute!(backend, DisableMouseCapture)?;
            Write::flush(backend)?;
            self.last_pointer_shape = None;
        }
        Ok(())
    }

    /// Copies `text` into the terminal emulator's system clipboard using OSC 52.
    pub fn copy_to_clipboard(&mut self, text: &str) -> TuiResult<()> {
        if text.is_empty() {
            return Ok(());
        }
        let backend = self.terminal.backend_mut();
        backend.write_all(&osc52_clipboard_bytes(text))?;
        Write::flush(backend)?;
        Ok(())
    }

    /// Returns a mutable reference to the underlying Ratatui [`Terminal`].
    pub const fn terminal_mut(&mut self) -> &mut Terminal<FlagSafeBackend<Stdout>> {
        &mut self.terminal
    }

    /// Renders a frame, optionally performing a full clear + redraw wrapped in DEC Private Mode
    /// 2026 (`BeginSynchronizedUpdate` / `EndSynchronizedUpdate`) so supporting terminals apply
    /// the wipe and new frame atomically with zero flicker and zero leftover ghost characters.
    pub fn draw_frame<F>(&mut self, full_clear: bool, render_fn: F) -> TuiResult<()>
    where
        F: FnOnce(&mut Frame<'_>),
    {
        if full_clear {
            let _ = execute!(self.terminal.backend_mut(), BeginSynchronizedUpdate);
            let clear_res = self.terminal.clear();
            let draw_res = clear_res.and_then(|()| self.terminal.draw(render_fn).map(|_| ()));
            let _ = execute!(self.terminal.backend_mut(), EndSynchronizedUpdate);
            draw_res?;
        } else {
            self.terminal.draw(render_fn)?;
        }
        Ok(())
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
        let disable_mouse = MOUSE_CAPTURE_ACTIVE.swap(false, Ordering::SeqCst);
        let _ = disable_raw_mode();
        let mut stdout = io::stdout();
        if disable_mouse {
            let _ = stdout.write_all(OSC22_RESET);
            let _ = execute!(
                stdout,
                DisableMouseCapture,
                EndSynchronizedUpdate,
                LeaveAlternateScreen
            );
        } else {
            let _ = execute!(stdout, EndSynchronizedUpdate, LeaveAlternateScreen);
        }
    }
}

fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        restore_terminal_best_effort();
        previous(panic_info);
    }));
}

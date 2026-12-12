//! Keyboard-first and mouse-friendly (`btop`/`htop`-style) input mapping and hit-testing for `gpterm-tui`.

use crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use gpterm_api::SeasonYear;
use gpterm_core::StandingsKind;
use ratatui::layout::{Position, Rect};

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
    /// Navigate back one level (`Esc`).
    Back,
    /// Navigate back in cross-view jump history (`Backspace` / `Alt+←`), falling back to [`Self::Back`].
    NavBack,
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
    /// Toggle terminal mouse capture on/off (`m`) for native terminal text selection.
    ToggleMouseCapture,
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
        KeyCode::Left if event.modifiers.contains(KeyModifiers::ALT) => Some(TuiCommand::NavBack),
        KeyCode::Left | KeyCode::Char('h') => Some(TuiCommand::PrevSubTab),
        KeyCode::Right | KeyCode::Char('l') => Some(TuiCommand::NextSubTab),
        KeyCode::Enter => Some(TuiCommand::Enter),
        KeyCode::Esc => Some(TuiCommand::Back),
        KeyCode::Backspace => Some(TuiCommand::NavBack),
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
        KeyCode::Char('m') => Some(TuiCommand::ToggleMouseCapture),
        KeyCode::Char('?') => Some(TuiCommand::ToggleHelp),
        _ => None,
    }
}

/// Cross-view deep-link destination triggered by clicking a link inside `Details & Visuals`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NavTarget {
    /// Jump to Calendar → Grand Prix Weekend detail for an event.
    CalendarEvent {
        /// Event short code or name query (e.g., `"THA"`, `"VAL"`).
        event_query: String,
        /// Optional season year to target.
        season: Option<SeasonYear>,
        /// Optional category slug (e.g., `"motogp"`).
        category: Option<String>,
    },
    /// Jump to the Riders tab and auto-select the matching rider.
    Rider {
        /// Rider display name to highlight once loaded.
        name: String,
        /// Optional season year to target.
        season: Option<SeasonYear>,
        /// Optional category slug (e.g., `"motogp"`, `"moto2"`).
        category: Option<String>,
    },
    /// Jump to the Teams tab and auto-select the matching team.
    Team {
        /// Team name to highlight once loaded.
        name: String,
        /// Optional season year to target.
        season: Option<SeasonYear>,
        /// Optional category slug (e.g., `"motogp"`).
        category: Option<String>,
    },
    /// Jump to Standings (Riders or Teams) for a specific historical season & category.
    Standings {
        /// Target standings sub-tab (`Riders` or `Teams`).
        kind: StandingsKind,
        /// Season year to open.
        season: SeasonYear,
        /// Category slug (e.g., `"motogp"`, `"moto2"`, `"moto3"`).
        category: String,
        /// Rider or team name to auto-select once loaded.
        highlight_name: String,
    },
}

/// Semantic action associated with a clickable UI region.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitAction {
    /// Execute a standard semantic [`TuiCommand`].
    Command(TuiCommand),
    /// Switch directly to a Standings sub-tab (`Riders`, `BMW M Award`, `Teams`, `Constructors`).
    SelectSubTab(StandingsKind),
    /// Select a specific logical row index in the active main table.
    SelectTableRow(usize),
    /// Follow a cross-view [`NavTarget`] indexed in [`HitMap::nav_target`].
    Navigate(usize),
}

/// Scrollable region targeted by a mouse wheel event.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScrollTarget {
    /// Left-hand primary table (moves selection up/down).
    Table,
    /// Right-hand `Details & Visuals` panel (scrolls text up/down).
    Details,
    /// Pointer is outside scrollable panels.
    None,
}

/// Hit-testing descriptor for the active left-hand table body.
#[derive(Debug, Clone)]
struct TableHitRegion {
    body_area: Rect,
    panel_area: Rect,
    offset: usize,
    row_count: usize,
    visual_to_logical: Option<Vec<Option<usize>>>,
    drillable: bool,
}

/// Render-time map of exact interactive rectangles (`Rect`) for mouse click & wheel routing.
///
/// Rebuilt automatically on each [`crate::views::render`] pass so hit-testing stays 100%
/// aligned across terminal sizes, EN/FR labels, Dev Mode drawers, and grouped tables.
#[derive(Debug, Clone, Default)]
pub struct HitMap {
    click_zones: Vec<(Rect, HitAction)>,
    nav_targets: Vec<NavTarget>,
    table: Option<TableHitRegion>,
    details_panel: Option<Rect>,
    active_popup: Option<Rect>,
}

impl HitMap {
    /// Clears all recorded regions before rendering the next frame.
    pub fn clear(&mut self) {
        self.click_zones.clear();
        self.nav_targets.clear();
        self.table = None;
        self.details_panel = None;
        self.active_popup = None;
    }

    /// Registers a clickable rectangle that triggers `action` on left-click.
    pub fn push_click(&mut self, rect: Rect, action: HitAction) {
        if rect.width > 0 && rect.height > 0 {
            self.click_zones.push((rect, action));
        }
    }

    /// Registers a clickable cross-view hyperlink rectangle targeting `target`.
    pub fn push_nav(&mut self, rect: Rect, target: NavTarget) {
        if rect.width > 0 && rect.height > 0 {
            let idx = self.nav_targets.len();
            self.nav_targets.push(target);
            self.click_zones.push((rect, HitAction::Navigate(idx)));
        }
    }

    /// Looks up a registered cross-view [`NavTarget`] by its [`HitAction::Navigate`] index.
    #[must_use]
    pub fn nav_target(&self, index: usize) -> Option<&NavTarget> {
        self.nav_targets.get(index)
    }

    /// Registers a standard 1:1 bordered Ratatui table (1-row top border + 1-row header + data rows).
    pub fn set_simple_table(
        &mut self,
        table_area: Rect,
        offset: usize,
        row_count: usize,
        drillable: bool,
    ) {
        let body_area = table_body_rect(table_area);
        self.table = Some(TableHitRegion {
            body_area,
            panel_area: table_area,
            offset,
            row_count,
            visual_to_logical: None,
            drillable,
        });
    }

    /// Registers a bordered Ratatui table with non-selectable visual rows (spacers/section headers)
    /// via a `visual_to_logical` lookup table.
    pub fn set_mapped_table(
        &mut self,
        table_area: Rect,
        offset: usize,
        visual_to_logical: Vec<Option<usize>>,
        drillable: bool,
    ) {
        let body_area = table_body_rect(table_area);
        let row_count = visual_to_logical.len();
        self.table = Some(TableHitRegion {
            body_area,
            panel_area: table_area,
            offset,
            row_count,
            visual_to_logical: Some(visual_to_logical),
            drillable,
        });
    }

    /// Registers the right-hand `Details & Visuals` panel area for contextual wheel scrolling.
    pub const fn set_details_panel(&mut self, rect: Rect) {
        self.details_panel = Some(rect);
    }

    /// Registers an active centered modal popup (`?` Help or `z` Zoom) so outside clicks close it.
    pub const fn set_active_popup(&mut self, rect: Rect) {
        self.active_popup = Some(rect);
    }

    /// Returns the active modal popup bounds, if any.
    #[must_use]
    pub const fn active_popup(&self) -> Option<Rect> {
        self.active_popup
    }

    /// Resolves a left-click at `(col, row)` into `(HitAction, is_drillable_table_row)`.
    ///
    /// Explicit widget zones (tabs, sub-tabs, footer buttons, visual zoom/open controls) are
    /// checked in reverse registration order (most recently rendered / topmost first), followed
    /// by main table rows.
    #[must_use]
    pub fn resolve_click(&self, col: u16, row: u16) -> Option<(HitAction, bool)> {
        let pos = Position::new(col, row);
        for &(rect, action) in self.click_zones.iter().rev() {
            if rect.contains(pos) {
                return Some((action, false));
            }
        }

        let table = self.table.as_ref()?;
        if !table.body_area.contains(pos) {
            return None;
        }
        let visual_idx = table.offset + usize::from(row - table.body_area.y);
        if let Some(map) = &table.visual_to_logical {
            let logical = map.get(visual_idx).copied().flatten()?;
            Some((HitAction::SelectTableRow(logical), table.drillable))
        } else if visual_idx < table.row_count {
            Some((HitAction::SelectTableRow(visual_idx), table.drillable))
        } else {
            None
        }
    }

    /// Determines which scrollable panel lies under `(col, row)`.
    #[must_use]
    pub fn scroll_target(&self, col: u16, row: u16) -> ScrollTarget {
        let pos = Position::new(col, row);
        if self.details_panel.is_some_and(|r| r.contains(pos)) {
            return ScrollTarget::Details;
        }
        if self
            .table
            .as_ref()
            .is_some_and(|t| t.panel_area.contains(pos))
        {
            return ScrollTarget::Table;
        }
        ScrollTarget::None
    }
}

const fn table_body_rect(table_area: Rect) -> Rect {
    if table_area.width <= 2 || table_area.height <= 3 {
        return Rect::new(table_area.x, table_area.y, 0, 0);
    }
    Rect::new(
        table_area.x + 1,
        table_area.y + 2,
        table_area.width - 2,
        table_area.height - 3,
    )
}

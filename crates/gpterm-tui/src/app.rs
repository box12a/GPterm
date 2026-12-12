//! Interactive TUI state container (`TuiApp`), async data/image orchestration,
//! and Crossterm + Tokio event loop (`run_tui`).

use std::collections::{HashMap, HashSet, VecDeque};
use std::time::{Duration, Instant};

use chrono::{DateTime, Utc};
use crossterm::event::{self, Event, EventStream, MouseButton, MouseEvent, MouseEventKind};
use futures_util::StreamExt;
use gpterm_api::{MotoGpClient, SeasonYear};
use gpterm_core::domain::{
    BmwAwardStandings, Category, ChampionshipHistoryEntry, CircuitSpecs, EventDetail, EventSummary,
    GroupStandings, LiveTimingSnapshot, RiderProfile, RiderStandings, Season,
    SessionClassification, TeamProfile,
};
use gpterm_core::{
    CachePolicy, Locale, MotoGpService, RequestTrace, Route, StandingsKind, TextKey,
};
use image::DynamicImage;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::TableState;
use ratatui_image::picker::{Picker, ProtocolType};
use ratatui_image::protocol::StatefulProtocol;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;
use tracing::debug;

use crate::error::TuiResult;
use crate::images::{
    PhotoCrop, decode_image_bytes, detect_image_picker, graphics_protocol_label,
    open_file_in_system_viewer, render_braille_circuit, render_braille_photo,
};
use crate::input::{HitAction, HitMap, NavTarget, ScrollTarget, TuiCommand, map_key_event};
use crate::terminal::{PointerShape, TerminalGuard};
use crate::theme::{ColorMode, TuiTheme};
use crate::views;

/// Maximum number of decoded visual assets retained simultaneously in RAM (LRU-evicted).
pub const MAX_RAM_IMAGES: usize = 24;

/// Maximum number of rendered Braille line buffers cached across frames to avoid
/// recomputing ~12 MiB turn-badge masks and RGB conversions on every countdown tick / hover.
const MAX_BRAILLE_CACHE: usize = 8;

/// Distinguishes Braille circuit maps from Braille portrait/team photo renders in the frame cache.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BrailleRenderKind {
    Circuit,
    Photo(PhotoCrop),
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct BrailleCacheKey {
    url: String,
    width: u16,
    height: u16,
    color_mode: ColorMode,
    kind: BrailleRenderKind,
}

/// Top-level navigation tabs in `gpterm-tui`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Tab {
    /// Live timing tower (`1`).
    Live,
    /// Championship standings (`2`).
    Standings,
    /// Season calendar, weekend details, and session classifications (`3`).
    Calendar,
    /// Official riders roster (`4`).
    Riders,
    /// Official teams roster (`5`).
    Teams,
}

impl Tab {
    /// All tabs in display order.
    pub const ALL: [Self; 5] = [
        Self::Live,
        Self::Standings,
        Self::Calendar,
        Self::Riders,
        Self::Teams,
    ];

    /// Localized [`TextKey`] for this tab's label.
    pub const fn label_key(self) -> TextKey {
        match self {
            Self::Live => TextKey::TabLive,
            Self::Standings => TextKey::TabStandings,
            Self::Calendar => TextKey::TabCalendar,
            Self::Riders => TextKey::TabRiders,
            Self::Teams => TextKey::TabTeams,
        }
    }

    /// Returns the next tab cyclically.
    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::Live => Self::Standings,
            Self::Standings => Self::Calendar,
            Self::Calendar => Self::Riders,
            Self::Riders => Self::Teams,
            Self::Teams => Self::Live,
        }
    }

    /// Returns the previous tab cyclically.
    #[must_use]
    pub const fn prev(self) -> Self {
        match self {
            Self::Live => Self::Teams,
            Self::Standings => Self::Live,
            Self::Calendar => Self::Standings,
            Self::Riders => Self::Calendar,
            Self::Teams => Self::Riders,
        }
    }
}

/// Active visual asset that can be expanded in the centered fullscreen zoom popup (`z`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZoomTarget {
    /// Official circuit map with marker legend and optional technical specifications.
    Circuit {
        /// Optional circuit SVG/PNG asset URL.
        url: Option<String>,
        /// Human-readable circuit name.
        name: String,
        /// Optional official circuit technical specifications.
        specs: Option<CircuitSpecs>,
    },
    /// Official rider portrait or team photograph rendered in full resolution.
    Photo {
        /// Asset URL of the rider portrait or team picture.
        url: String,
        /// Primary heading (rider full name or team name).
        title: String,
        /// Secondary caption (team/constructor name).
        subtitle: Option<String>,
    },
}

/// Active drill-down level within the Calendar tab (`Calendar` -> `Event` -> `Session`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalendarDrill {
    /// Season calendar list of Grands Prix (and optional tests).
    List,
    /// Single Grand Prix weekend overview (format, sessions, weather, starting grid).
    Event {
        /// Optional event short code / query (`None` resolves live or latest event).
        event_query: Option<String>,
    },
    /// Single session classification (Practice, Qualifying, Sprint, Race, Test).
    Session {
        /// Session short code (e.g., `"FP1"`, `"PR"`, `"Q2"`, `"SQ"`, `"SPR"`, `"RAC"`).
        session_query: String,
        /// Optional parent event short code / query.
        event_query: Option<String>,
    },
}

/// Runtime options passed from `gpterm` CLI / config into [`run_tui`].
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone)]
pub struct TuiOptions {
    /// Initial UI language (`en` or `fr`).
    pub locale: Locale,
    /// Default championship category slug (e.g., `"motogp"`).
    pub default_category: String,
    /// Live timing auto-refresh polling interval in milliseconds.
    pub poll_interval_ms: u64,
    /// Whether terminal image rendering is enabled (`false` when `--no-images`).
    pub show_images: bool,
    /// Whether ANSI official colors are enabled (`false` when `--no-color` or `NO_COLOR`).
    pub use_colors: bool,
    /// Whether Unicode flag emojis are enabled (`false` when `--ascii-flags`).
    pub emoji_flags: bool,
    /// Whether Crossterm mouse click and scroll capture is enabled (`false` when `--no-mouse`).
    pub enable_mouse: bool,
    /// Whether Developer Mode (live API & cache request console) is enabled on startup (`--dev`).
    pub dev_mode: bool,
    /// Deep-link route parsed from CLI arguments.
    pub initial_route: Route,
}

impl Default for TuiOptions {
    fn default() -> Self {
        Self {
            locale: Locale::En,
            default_category: "motogp".to_owned(),
            poll_interval_ms: 3_000,
            show_images: true,
            use_colors: true,
            emoji_flags: true,
            enable_mouse: true,
            dev_mode: false,
            initial_route: Route::Dashboard,
        }
    }
}

/// Outcome returned by [`TuiApp::apply_mouse_event`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MouseOutcome {
    /// Whether the active view requires a fresh async data fetch from [`MotoGpService`].
    pub needs_fetch: bool,
    /// Whether the user clicked an `Open HD` action (`o`) to open the cached visual externally.
    pub open_external: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct LastRowClick {
    tab: Tab,
    drill: CalendarDrill,
    row: usize,
    at: Instant,
}

/// Deferred row selection applied once an async tab/standings fetch finishes after a cross-link jump.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingSelect {
    /// Highlight the rider matching `name` on the Riders tab.
    RiderName(String),
    /// Highlight the team matching `name` on the Teams tab.
    TeamName(String),
    /// Highlight the rider/team row matching `name` on Standings.
    StandingName(String),
    /// Restore an exact row index after popping navigation history.
    RowIndex(usize),
}

/// Saved screen state pushed onto [`TuiApp::nav_history`] before following a cross-view hyperlink.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavSnapshot {
    /// Previous active tab.
    pub active_tab: Tab,
    /// Previous standings sub-tab.
    pub standings_kind: StandingsKind,
    /// Previous calendar drill state.
    pub calendar_drill: CalendarDrill,
    /// Previous explicit season selection.
    pub selected_season: Option<SeasonYear>,
    /// Previous resolved season year.
    pub resolved_season_year: Option<SeasonYear>,
    /// Previous category slug.
    pub selected_category: String,
    /// Previous selected row index in the active table.
    pub selected_row: Option<usize>,
}

/// Loaded standings table payload for the active [`StandingsKind`].
#[derive(Debug, Clone)]
pub enum StandingsData {
    /// World Championship Rider Standings.
    Riders(RiderStandings),
    /// BMW M Award Qualifying Standings.
    BmwAward(BmwAwardStandings),
    /// Teams Championship Standings.
    Teams(GroupStandings),
    /// Constructors Championship Standings.
    Constructors(GroupStandings),
}

/// Complete interactive TUI state rendered by [`views::render`].
#[allow(clippy::struct_excessive_bools)]
pub struct TuiApp {
    /// Active UI language (`en` or `fr`).
    pub locale: Locale,
    /// Visual theme (transparent background + official TrueColor/256c/mono).
    pub theme: TuiTheme,
    /// Whether terminal images are enabled.
    pub show_images: bool,
    /// Whether Unicode flag emojis are enabled (`false` = ASCII `[ES]` tags).
    pub emoji_flags: bool,
    /// Optional fixed UTC clock override for deterministic countdown rendering in tests.
    pub now_override: Option<DateTime<Utc>>,
    /// Active top-level tab.
    pub active_tab: Tab,
    /// Active standings sub-tab.
    pub standings_kind: StandingsKind,
    /// Active calendar drill-down state.
    pub calendar_drill: CalendarDrill,
    /// Whether calendar includes official pre/post-season tests.
    pub include_tests: bool,
    /// Selected season year (`None` = auto/current season).
    pub selected_season: Option<SeasonYear>,
    /// Resolved season year shown in header.
    pub resolved_season_year: Option<SeasonYear>,
    /// Selected category query/slug (e.g., `"motogp"`, `"moto2"`, `"moto3"`).
    pub selected_category: String,
    /// Available seasons fetched from Results API for `[` / `]` cycling.
    pub seasons: Vec<Season>,
    /// Available categories fetched for the active season for `c` cycling.
    pub categories: Vec<Category>,
    /// Live timing snapshot.
    pub live: Option<LiveTimingSnapshot>,
    /// Standings data for active sub-tab.
    pub standings: Option<StandingsData>,
    /// Season calendar events.
    pub calendar_events: Vec<EventSummary>,
    /// Loaded Grand Prix weekend detail.
    pub event_detail: Option<EventDetail>,
    /// Loaded session classification.
    pub session_classification: Option<SessionClassification>,
    /// Official riders roster.
    pub riders: Vec<RiderProfile>,
    /// Official teams roster.
    pub teams: Vec<TeamProfile>,
    /// Selected row state for Live table.
    pub live_table: TableState,
    /// Selected row state for Standings table.
    pub standings_table: TableState,
    /// Selected row state for Calendar list.
    pub calendar_table: TableState,
    /// Selected row state for Event sessions table.
    pub event_sessions_table: TableState,
    /// Selected row state for Session classification table.
    pub session_table: TableState,
    /// Selected row state for Riders table.
    pub riders_table: TableState,
    /// Selected row state for Teams table.
    pub teams_table: TableState,
    /// Whether live timing auto-refresh is enabled.
    pub auto_refresh: bool,
    /// Configured live timing polling interval in milliseconds (minimum `1000`).
    pub poll_interval_ms: u64,
    /// Whether the help overlay (`?`) is open.
    pub show_help: bool,
    /// Whether the zoomed fullscreen circuit map popup (`z`) is open.
    pub show_circuit_zoom: bool,
    /// Whether the Developer Mode request console drawer (`D` / `--dev`) is open.
    pub dev_mode: bool,
    /// Recent API and disk-cache request traces displayed in Developer Mode.
    pub request_traces: Vec<RequestTrace>,
    /// Whether circuit maps should use 2×4 colored Unicode Braille instead of chunky Halfblocks.
    /// Automatically `false` on terminals supporting native HD protocols (Kitty / Sixel / iTerm2).
    pub use_braille_circuits: bool,
    /// Detected terminal graphics protocol label (displayed in Developer Mode `D`).
    pub graphics_protocol: &'static str,
    /// Whether a background data fetch is in flight.
    pub is_loading: bool,
    /// Recoverable error banner message if the last request failed.
    pub last_error: Option<String>,
    /// Temporary non-error informational notice shown above the footer (auto-clears after ~4s).
    pub info_banner: Option<(String, Instant)>,
    /// Decoded & protocol-wrapped terminal images keyed by asset URL (native HD mode only).
    pub images: HashMap<String, StatefulProtocol>,
    /// Decoded normalized RGB images cached for 2×4 Braille rendering and zoom popup (Braille mode only).
    pub raw_images: HashMap<String, DynamicImage>,
    /// Least-recently-used ordering of cached image URLs (capped at [`MAX_RAM_IMAGES`]).
    image_lru: VecDeque<String>,
    /// Bounded cache of rendered Braille `Vec<Line<'static>>` buffers keyed by URL, rect, color mode, and variant.
    braille_cache: VecDeque<(BrailleCacheKey, Vec<Line<'static>>)>,
    /// Asset URLs currently being downloaded/decoded in the background.
    pending_images: HashSet<String>,
    /// Asset URLs that failed to download/decode (avoid tight retry loops).
    failed_images: HashSet<String>,
    /// Vertical scroll offset (in wrapped lines) for the `Details & Visuals` side panel.
    pub details_scroll: u16,
    /// Maximum vertical scroll offset computed on the last render of `Details & Visuals`.
    pub details_max_scroll: u16,
    /// Monotonic generation counter to discard stale async fetch responses.
    fetch_generation: u64,
    /// Set when a full terminal clear (`\x1b[2J`) is needed before the next draw
    /// (reserved strictly for `Ctrl+L` and clearing native Sixel/Kitty/iTerm2 overlays).
    needs_clear: bool,
    /// Dirty flag indicating that visible UI state changed and an incremental redraw is needed.
    needs_redraw: bool,
    /// Render-time map of clickable/scrollable UI rectangles for mouse support.
    pub hit_map: HitMap,
    /// Currently mouse-hovered clickable control (tabs, sub-tabs, footer buttons, `(z)`/`(o)`).
    pub hovered_action: Option<HitAction>,
    /// Desired OS mouse pointer shape (emitted via OSC 22 only when changed).
    pub pointer_shape: PointerShape,
    /// Tracks the previous table row click for double-click drill-down (`Enter`).
    last_row_click: Option<LastRowClick>,
    /// Browser-style back stack populated when following cross-view links in `Details & Visuals`.
    pub nav_history: Vec<NavSnapshot>,
    /// Optional row to auto-select once the target view finishes loading after a cross-link jump.
    pub pending_select: Option<PendingSelect>,
    /// Cached previous championship seasons per rider (`(legacy_id, before_season_year)`).
    pub rider_history: HashMap<(u64, u16), Vec<ChampionshipHistoryEntry>>,
    /// In-flight rider championship history requests.
    pending_rider_history: HashSet<(u64, u16)>,
    /// Rider history lookups that failed transiently (retried on explicit `r` refresh).
    failed_rider_history: HashSet<(u64, u16)>,
    /// Cached previous championship seasons per team (`(team_name_lower, category_slug, before_season_year)`).
    pub team_history: HashMap<(String, String, u16), Vec<ChampionshipHistoryEntry>>,
    /// In-flight team championship history requests.
    pending_team_history: HashSet<(String, String, u16)>,
    /// Team history lookups that failed transiently (retried on explicit `r` refresh).
    failed_team_history: HashSet<(String, String, u16)>,
    /// Set by `TuiCommand::Refresh` (`r`) so the next fetch bypasses disk cache once.
    force_refresh_next: bool,
    /// Whether the event loop should exit cleanly.
    pub should_quit: bool,
}

impl TuiApp {
    /// Initializes [`TuiApp`] from [`TuiOptions`], deep-linking into `options.initial_route`.
    pub fn new(options: TuiOptions) -> Self {
        let mut app = Self {
            locale: options.locale,
            theme: TuiTheme::detect(options.use_colors),
            show_images: options.show_images,
            emoji_flags: options.emoji_flags,
            now_override: None,
            active_tab: Tab::Live,
            standings_kind: StandingsKind::Riders,
            calendar_drill: CalendarDrill::List,
            include_tests: false,
            selected_season: None,
            resolved_season_year: None,
            selected_category: options.default_category,
            seasons: Vec::new(),
            categories: Vec::new(),
            live: None,
            standings: None,
            calendar_events: Vec::new(),
            event_detail: None,
            session_classification: None,
            riders: Vec::new(),
            teams: Vec::new(),
            live_table: TableState::default(),
            standings_table: TableState::default(),
            calendar_table: TableState::default(),
            event_sessions_table: TableState::default(),
            session_table: TableState::default(),
            riders_table: TableState::default(),
            teams_table: TableState::default(),
            auto_refresh: true,
            poll_interval_ms: options.poll_interval_ms.max(1_000),
            show_help: false,
            show_circuit_zoom: false,
            dev_mode: options.dev_mode,
            request_traces: Vec::new(),
            use_braille_circuits: true,
            graphics_protocol: if options.show_images {
                "Text (Braille circuits)"
            } else {
                "Disabled"
            },
            is_loading: false,
            last_error: None,
            info_banner: None,
            images: HashMap::new(),
            raw_images: HashMap::new(),
            image_lru: VecDeque::new(),
            braille_cache: VecDeque::new(),
            pending_images: HashSet::new(),
            failed_images: HashSet::new(),
            details_scroll: 0,
            details_max_scroll: 0,
            fetch_generation: 0,
            needs_clear: false,
            needs_redraw: true,
            hit_map: HitMap::default(),
            hovered_action: None,
            pointer_shape: PointerShape::Default,
            last_row_click: None,
            nav_history: Vec::new(),
            pending_select: None,
            rider_history: HashMap::new(),
            pending_rider_history: HashSet::new(),
            failed_rider_history: HashSet::new(),
            team_history: HashMap::new(),
            pending_team_history: HashSet::new(),
            failed_team_history: HashSet::new(),
            force_refresh_next: false,
            should_quit: false,
        };

        app.apply_initial_route(&options.initial_route);
        app
    }

    fn apply_initial_route(&mut self, route: &Route) {
        match route {
            Route::Dashboard => {
                self.active_tab = Tab::Live;
            }
            Route::LiveTiming { category } => {
                self.active_tab = Tab::Live;
                if let Some(cat) = category {
                    self.selected_category.clone_from(cat);
                }
            }
            Route::Standings {
                kind,
                season,
                category,
            } => {
                self.active_tab = Tab::Standings;
                self.standings_kind = *kind;
                self.selected_season = *season;
                self.resolved_season_year = *season;
                if let Some(cat) = category {
                    self.selected_category.clone_from(cat);
                }
            }
            Route::Calendar {
                season,
                include_tests,
            } => {
                self.active_tab = Tab::Calendar;
                self.calendar_drill = CalendarDrill::List;
                self.selected_season = *season;
                self.resolved_season_year = *season;
                self.include_tests = *include_tests;
            }
            Route::EventDetail {
                event_query,
                season,
                category,
            } => {
                self.active_tab = Tab::Calendar;
                self.calendar_drill = CalendarDrill::Event {
                    event_query: event_query.clone(),
                };
                self.selected_season = *season;
                self.resolved_season_year = *season;
                if let Some(cat) = category {
                    self.selected_category.clone_from(cat);
                }
            }
            Route::SessionClassification {
                session_query,
                event_query,
                season,
                category,
            } => {
                self.active_tab = Tab::Calendar;
                self.calendar_drill = CalendarDrill::Session {
                    session_query: session_query.clone(),
                    event_query: event_query.clone(),
                };
                self.selected_season = *season;
                self.resolved_season_year = *season;
                if let Some(cat) = category {
                    self.selected_category.clone_from(cat);
                }
            }
            Route::Riders { season, category } => {
                self.active_tab = Tab::Riders;
                self.selected_season = *season;
                self.resolved_season_year = *season;
                if let Some(cat) = category {
                    self.selected_category.clone_from(cat);
                }
            }
            Route::Teams { season, category } => {
                self.active_tab = Tab::Teams;
                self.selected_season = *season;
                self.resolved_season_year = *season;
                if let Some(cat) = category {
                    self.selected_category.clone_from(cat);
                }
            }
            Route::Replay { path } => {
                self.active_tab = Tab::Live;
                self.last_error = Some(format!(
                    "Local session replay ('{}') arrives in Milestone 4.",
                    path.display()
                ));
            }
        }
    }

    /// Returns the official visual asset URL (circuit map, rider portrait, team banner)
    /// relevant to the currently active tab and highlighted row.
    pub fn current_image_url(&self) -> Option<&str> {
        match self.active_tab {
            Tab::Live => self
                .live
                .as_ref()
                .and_then(|snap| snap.circuit_asset_url.as_deref()),
            Tab::Standings => None,
            Tab::Calendar => match &self.calendar_drill {
                CalendarDrill::List => None,
                CalendarDrill::Event { .. } | CalendarDrill::Session { .. } => self
                    .event_detail
                    .as_ref()
                    .and_then(|d| d.circuit_image_url.as_deref()),
            },
            Tab::Riders => {
                let idx = self.riders_table.selected().unwrap_or(0);
                self.riders
                    .get(idx)
                    .and_then(|r| r.portrait_url.as_deref().or(r.flag_url.as_deref()))
            }
            Tab::Teams => {
                let idx = self.teams_table.selected().unwrap_or(0);
                self.teams.get(idx).and_then(|t| t.picture_url.as_deref())
            }
        }
    }

    /// Consumes and returns whether the terminal should perform a full clear before drawing.
    pub const fn take_needs_clear(&mut self) -> bool {
        let flag = self.needs_clear;
        self.needs_clear = false;
        flag
    }

    /// Marks the TUI dirty so the event loop emits an incremental frame diff on the next tick.
    pub const fn mark_dirty(&mut self) {
        self.needs_redraw = true;
    }

    /// Consumes and returns whether the TUI has pending visual changes to draw.
    pub const fn take_needs_redraw(&mut self) -> bool {
        let flag = self.needs_redraw || self.needs_clear;
        self.needs_redraw = false;
        flag
    }

    /// Returns `Some(current_utc_secs)` when the Live tab has an active countdown whose displayed
    /// second has advanced since `last_second`.
    pub fn next_countdown_second(&self, last_second: i64) -> Option<i64> {
        if self.active_tab != Tab::Live {
            return None;
        }
        let has_countdown = self.live.as_ref().is_some_and(|s| s.next_up.is_some());
        if !has_countdown {
            return None;
        }
        let now_sec = self.current_utc().timestamp();
        (now_sec != last_second).then_some(now_sec)
    }

    /// Returns the current UTC timestamp (using `now_override` when set in tests).
    pub fn current_utc(&self) -> DateTime<Utc> {
        self.now_override.unwrap_or_else(Utc::now)
    }

    /// Returns `true` when Live Timing should actively poll the API at `poll_interval`:
    /// only when `auto_refresh` is enabled AND either the session is non-finished
    /// (`Live`, `RedFlag`, `Interrupted`, `Delayed`) or an active scheduled session window
    /// (`[T-2 min, end + 15 min]`) is still awaiting start/completion.
    pub fn is_live_polling_active(&self) -> bool {
        if !self.auto_refresh {
            return false;
        }
        let Some(snapshot) = &self.live else {
            return false;
        };
        snapshot.should_poll_live_at(self.current_utc())
    }

    /// Returns the active circuit `(image_url, circuit_name)` when the current screen has a circuit map.
    pub fn active_circuit_context(&self) -> (Option<String>, String) {
        match self.active_tab {
            Tab::Live => self.live.as_ref().map_or_else(
                || (None, String::new()),
                |snap| (snap.circuit_asset_url.clone(), snap.circuit_name.clone()),
            ),
            Tab::Calendar if !matches!(self.calendar_drill, CalendarDrill::List) => {
                self.event_detail.as_ref().map_or_else(
                    || (None, String::new()),
                    |d| (d.circuit_image_url.clone(), d.event.circuit_name.clone()),
                )
            }
            _ => (None, String::new()),
        }
    }

    /// Returns the active circuit technical specifications when available for the current view.
    pub fn active_circuit_specs(&self) -> Option<&CircuitSpecs> {
        match self.active_tab {
            Tab::Live => self.live.as_ref().and_then(|s| s.circuit_specs.as_ref()),
            Tab::Calendar if !matches!(self.calendar_drill, CalendarDrill::List) => self
                .event_detail
                .as_ref()
                .and_then(|d| d.circuit_specs.as_ref()),
            _ => None,
        }
    }

    /// Returns `true` when the active terminal supports native HD pixel protocols
    /// (`Kitty`, `Sixel`, or `iTerm2`) and images are enabled.
    #[must_use]
    pub const fn supports_native_hd_images(&self) -> bool {
        self.show_images && !self.use_braille_circuits
    }

    /// Returns the official visual asset URL (rider portrait, team photo, or circuit map)
    /// that can be opened in the operating system's default viewer via `o`.
    pub fn openable_visual_url(&self) -> Option<&str> {
        self.current_image_url()
    }

    /// Returns the active zoomable visual target (circuit map, rider portrait, or team photo)
    /// for the `z` fullscreen popup, or `None` when the current screen has no zoomable visual.
    pub fn active_zoom_target(&self) -> Option<ZoomTarget> {
        match self.active_tab {
            Tab::Live => self.live.as_ref().and_then(|snap| {
                if snap.circuit_asset_url.is_none() && snap.circuit_name.is_empty() {
                    return None;
                }
                Some(ZoomTarget::Circuit {
                    url: snap.circuit_asset_url.clone(),
                    name: snap.circuit_name.clone(),
                    specs: snap.circuit_specs.clone(),
                })
            }),
            Tab::Calendar if !matches!(self.calendar_drill, CalendarDrill::List) => {
                self.event_detail.as_ref().and_then(|d| {
                    if d.circuit_image_url.is_none() && d.event.circuit_name.is_empty() {
                        return None;
                    }
                    Some(ZoomTarget::Circuit {
                        url: d.circuit_image_url.clone(),
                        name: d.event.circuit_name.clone(),
                        specs: d.circuit_specs.clone(),
                    })
                })
            }
            Tab::Riders => {
                let idx = self.riders_table.selected().unwrap_or(0);
                let rider = self.riders.get(idx)?;
                let url = rider
                    .portrait_url
                    .clone()
                    .or_else(|| rider.flag_url.clone())?;
                let subtitle = match (&rider.team_name, &rider.constructor_name) {
                    (Some(team), Some(ctor)) if team != ctor => Some(format!("{team} • {ctor}")),
                    (Some(team), _) => Some(team.clone()),
                    (None, Some(ctor)) => Some(ctor.clone()),
                    (None, None) => None,
                };
                Some(ZoomTarget::Photo {
                    url,
                    title: rider.full_name.clone(),
                    subtitle,
                })
            }
            Tab::Teams => {
                let idx = self.teams_table.selected().unwrap_or(0);
                let team = self.teams.get(idx)?;
                let url = team.picture_url.clone()?;
                Some(ZoomTarget::Photo {
                    url,
                    title: team.name.clone(),
                    subtitle: team.constructor_name.clone(),
                })
            }
            _ => None,
        }
    }

    /// Returns `true` when the current view displays a circuit map, rider portrait, or team photo
    /// that can be zoomed via `z`.
    pub fn has_zoomable_circuit(&self) -> bool {
        self.active_zoom_target().is_some()
    }

    /// Applies a semantic [`TuiCommand`], returning `true` when the active view needs
    /// a fresh data fetch from [`MotoGpService`].
    #[allow(clippy::too_many_lines)]
    pub fn apply_command(&mut self, cmd: TuiCommand) -> bool {
        let native_hd = self.supports_native_hd_images();
        let mut ui_changed = self.info_banner.take().is_some();
        let needs_fetch = match cmd {
            TuiCommand::Quit => {
                self.should_quit = true;
                false
            }
            TuiCommand::ForceRedraw => {
                self.needs_clear = true;
                ui_changed = true;
                false
            }
            TuiCommand::ToggleHelp | TuiCommand::ToggleDevMode => {
                if cmd == TuiCommand::ToggleHelp {
                    self.show_help = !self.show_help;
                } else {
                    self.dev_mode = !self.dev_mode;
                }
                if native_hd {
                    self.needs_clear = true;
                }
                ui_changed = true;
                false
            }
            TuiCommand::ToggleCircuitZoom => {
                if self.show_circuit_zoom || self.has_zoomable_circuit() {
                    self.show_circuit_zoom = !self.show_circuit_zoom;
                    if native_hd {
                        self.needs_clear = true;
                    }
                    ui_changed = true;
                }
                false
            }
            TuiCommand::OpenVisualExternally => false,
            TuiCommand::ToggleLocale => {
                self.locale = if self.locale == Locale::En {
                    Locale::Fr
                } else {
                    Locale::En
                };
                ui_changed = true;
                false
            }
            TuiCommand::ToggleAutoRefresh => {
                self.auto_refresh = !self.auto_refresh;
                ui_changed = true;
                false
            }
            TuiCommand::SelectTab(tab) => {
                let changed = self.active_tab != tab;
                self.active_tab = tab;
                if changed {
                    self.pending_select = None;
                    if native_hd {
                        self.needs_clear = true;
                    }
                }
                changed
            }
            TuiCommand::NextTab | TuiCommand::PrevTab => {
                self.active_tab = if cmd == TuiCommand::NextTab {
                    self.active_tab.next()
                } else {
                    self.active_tab.prev()
                };
                self.pending_select = None;
                if native_hd {
                    self.needs_clear = true;
                }
                true
            }
            TuiCommand::MoveUp
            | TuiCommand::MoveDown
            | TuiCommand::MoveTop
            | TuiCommand::MoveBottom => {
                let changed = match cmd {
                    TuiCommand::MoveUp => self.move_selection(-1),
                    TuiCommand::MoveDown => self.move_selection(1),
                    TuiCommand::MoveTop => self.select_edge(true),
                    _ => self.select_edge(false),
                };
                self.on_selection_changed(changed);
                ui_changed = changed;
                false
            }
            TuiCommand::ScrollDetailsUp | TuiCommand::ScrollDetailsDown => {
                let prev = self.details_scroll;
                self.scroll_details(if cmd == TuiCommand::ScrollDetailsUp {
                    -3
                } else {
                    3
                });
                ui_changed = self.details_scroll != prev;
                false
            }
            TuiCommand::PrevSubTab => {
                self.pending_select = None;
                self.cycle_sub_tab(-1)
            }
            TuiCommand::NextSubTab => {
                self.pending_select = None;
                self.cycle_sub_tab(1)
            }
            TuiCommand::Enter => {
                let fetch = self.handle_enter();
                if fetch && native_hd {
                    self.needs_clear = true;
                }
                fetch
            }
            TuiCommand::Back => {
                let prev = self.calendar_drill.clone();
                let fetch = self.handle_back();
                if self.calendar_drill != prev {
                    ui_changed = true;
                    if native_hd {
                        self.needs_clear = true;
                    }
                }
                fetch
            }
            TuiCommand::NavBack => {
                if self.nav_history.is_empty() {
                    let prev = self.calendar_drill.clone();
                    let fetch = self.handle_back();
                    if self.calendar_drill != prev {
                        ui_changed = true;
                        if native_hd {
                            self.needs_clear = true;
                        }
                    }
                    fetch
                } else {
                    ui_changed = true;
                    self.navigate_back()
                }
            }
            TuiCommand::PrevSeason => {
                self.pending_select = None;
                self.step_season(1)
            }
            TuiCommand::NextSeason => {
                self.pending_select = None;
                self.step_season(-1)
            }
            TuiCommand::CycleCategory => {
                self.pending_select = None;
                self.cycle_category()
            }
            TuiCommand::ToggleTests => {
                if self.active_tab == Tab::Calendar
                    && matches!(self.calendar_drill, CalendarDrill::List)
                {
                    self.include_tests = !self.include_tests;
                    true
                } else {
                    false
                }
            }
            TuiCommand::Refresh => {
                self.failed_images.clear();
                self.failed_rider_history.clear();
                self.failed_team_history.clear();
                self.force_refresh_next = true;
                true
            }
        };
        if needs_fetch {
            self.reset_details_scroll();
            self.hovered_action = None;
            ui_changed = true;
        }
        if ui_changed {
            self.needs_redraw = true;
        }
        needs_fetch
    }

    /// Returns `true` when `url` is already decoded in RAM for the active rendering mode
    /// (`raw_images` in Braille mode, `images` in native HD pixel mode).
    #[must_use]
    pub fn has_cached_image(&self, url: &str) -> bool {
        if self.use_braille_circuits {
            self.raw_images.contains_key(url)
        } else {
            self.images.contains_key(url)
        }
    }

    /// Marks `url` as most-recently-used in the bounded RAM image LRU queue.
    pub fn touch_cached_image(&mut self, url: &str) {
        if let Some(pos) = self.image_lru.iter().position(|u| u == url)
            && let Some(entry) = self.image_lru.remove(pos)
        {
            self.image_lru.push_back(entry);
        }
    }

    /// Inserts a decoded image into the bounded RAM cache (`<= MAX_RAM_IMAGES`), storing only
    /// `raw_images` in Braille mode or only `images` (`StatefulProtocol`) in native HD pixel mode
    /// to eliminate duplicate uncompressed framebuffers and unbounded memory growth.
    pub fn cache_decoded_image(
        &mut self,
        url: String,
        dyn_img: DynamicImage,
        picker: Option<&Picker>,
    ) {
        if self.use_braille_circuits {
            self.images.remove(&url);
            self.raw_images.insert(url.clone(), dyn_img);
        } else if let Some(p) = picker {
            self.raw_images.remove(&url);
            let proto = p.new_resize_protocol(dyn_img);
            self.images.insert(url.clone(), proto);
        } else {
            self.raw_images.insert(url.clone(), dyn_img);
        }

        if let Some(pos) = self.image_lru.iter().position(|u| u == &url) {
            self.image_lru.remove(pos);
        }
        self.image_lru.push_back(url);

        while self.image_lru.len() > MAX_RAM_IMAGES {
            if let Some(evicted) = self.image_lru.pop_front() {
                self.raw_images.remove(&evicted);
                self.images.remove(&evicted);
                self.braille_cache.retain(|(k, _)| k.url != evicted);
            }
        }
    }

    /// Returns cached 2×4 Braille rendered lines for `(url, area, theme.mode(), kind)`, computing
    /// and memoizing them only on cache miss (avoiding ~12 MiB/frame allocations on countdown ticks).
    pub(crate) fn render_cached_braille(
        &mut self,
        url: &str,
        area: Rect,
        kind: BrailleRenderKind,
    ) -> Option<Vec<Line<'static>>> {
        let key = BrailleCacheKey {
            url: url.to_owned(),
            width: area.width,
            height: area.height,
            color_mode: self.theme.mode(),
            kind,
        };
        if let Some(pos) = self.braille_cache.iter().position(|(k, _)| *k == key)
            && let Some(entry) = self.braille_cache.remove(pos)
        {
            let lines = entry.1.clone();
            self.braille_cache.push_back(entry);
            self.touch_cached_image(url);
            return Some(lines);
        }

        let lines = {
            let raw_img = self.raw_images.get(url)?;
            match kind {
                BrailleRenderKind::Circuit => render_braille_circuit(raw_img, area, self.theme),
                BrailleRenderKind::Photo(crop) => {
                    render_braille_photo(raw_img, area, self.theme, crop)
                }
            }
        };
        self.touch_cached_image(url);
        self.braille_cache.push_back((key, lines.clone()));
        while self.braille_cache.len() > MAX_BRAILLE_CACHE {
            self.braille_cache.pop_front();
        }
        Some(lines)
    }

    /// Returns the number of memoized Braille frame renders currently in RAM (used in tests).
    #[must_use]
    pub fn braille_cache_len(&self) -> usize {
        self.braille_cache.len()
    }

    /// Reconciles [`Self::selected_category`] against [`Self::categories`] when stepping into a
    /// season that lacks the previously selected class (e.g., `2026 Moto2™ -> 2027 [MotoGP™]` or
    /// `2025 MotoE™ -> 2026`). Returns `true` if `selected_category` was updated.
    pub fn reconcile_selected_category(&mut self) -> bool {
        if self.categories.is_empty() {
            return false;
        }
        let current_norm = normalize_cat(&self.selected_category);
        if self
            .categories
            .iter()
            .any(|c| normalize_cat(&c.name) == current_norm)
        {
            return false;
        }
        let fallback = self
            .categories
            .iter()
            .find(|c| c.legacy_id == Some(3))
            .or_else(|| self.categories.first())
            .map(|c| c.name.clone());
        if let Some(next_cat) = fallback {
            self.selected_category = next_cat;
            if self.active_tab == Tab::Standings {
                self.standings = None;
                self.standings_table.select(None);
            }
            self.mark_dirty();
            return true;
        }
        false
    }

    fn active_tab_uses_category(&self) -> bool {
        matches!(self.active_tab, Tab::Standings | Tab::Riders | Tab::Teams)
            || (self.active_tab == Tab::Calendar
                && !matches!(self.calendar_drill, CalendarDrill::List))
    }

    /// Returns and clears the one-shot force-refresh flag set by [`TuiCommand::Refresh`].
    pub const fn take_force_refresh(&mut self) -> bool {
        let was = self.force_refresh_next;
        self.force_refresh_next = false;
        was
    }

    /// Sets a temporary non-error informational notice shown above the footer bar.
    pub fn show_info(&mut self, msg: impl Into<String>) {
        self.info_banner = Some((msg.into(), Instant::now()));
        self.needs_redraw = true;
    }

    /// Returns the currently active informational notice text if it has not expired yet.
    #[must_use]
    pub fn active_info_banner(&self) -> Option<&str> {
        self.info_banner.as_ref().map(|(msg, _)| msg.as_str())
    }

    /// Expires [`Self::info_banner`] once 4 seconds have elapsed, returning `true` if cleared.
    pub fn expire_info_banner(&mut self) -> bool {
        const INFO_TTL: Duration = Duration::from_secs(4);
        if self
            .info_banner
            .as_ref()
            .is_some_and(|(_, shown_at)| shown_at.elapsed() >= INFO_TTL)
        {
            self.info_banner = None;
            self.needs_redraw = true;
            return true;
        }
        false
    }

    /// Returns `true` when more than one championship category is available (or categories have
    /// not loaded yet) so `c Cat` can be displayed in the contextual footer.
    #[must_use]
    pub fn can_cycle_category(&self) -> bool {
        self.categories.len() != 1
    }

    /// Returns `true` when cross-view navigation history contains at least one previous page.
    #[must_use]
    pub fn can_nav_back(&self) -> bool {
        !self.nav_history.is_empty()
    }

    /// Returns the currently mouse-hovered cross-view [`NavTarget`], if any.
    #[must_use]
    pub fn hovered_nav_target(&self) -> Option<&NavTarget> {
        match self.hovered_action {
            Some(HitAction::Navigate(idx)) => self.hit_map.nav_target(idx),
            _ => None,
        }
    }

    /// Returns the active season year used for championship history lookbacks (`before_season`).
    #[must_use]
    pub fn active_season_year(&self) -> Option<SeasonYear> {
        self.selected_season.or(self.resolved_season_year)
    }

    /// Returns the loaded previous championship seasons for the currently highlighted rider, if cached.
    #[must_use]
    pub fn highlighted_rider_history(&self) -> Option<&[ChampionshipHistoryEntry]> {
        let idx = self.riders_table.selected().unwrap_or(0);
        let rider = self.riders.get(idx)?;
        let legacy_id = rider.legacy_id?;
        let season = self.active_season_year()?;
        self.rider_history
            .get(&(legacy_id, season.value()))
            .map(Vec::as_slice)
    }

    /// Returns `true` when a background championship history fetch is in flight for the selected rider.
    #[must_use]
    pub fn is_loading_highlighted_rider_history(&self) -> bool {
        let idx = self.riders_table.selected().unwrap_or(0);
        let Some(rider) = self.riders.get(idx) else {
            return false;
        };
        let (Some(legacy_id), Some(season)) = (rider.legacy_id, self.active_season_year()) else {
            return false;
        };
        self.pending_rider_history
            .contains(&(legacy_id, season.value()))
    }

    /// Returns the loaded previous championship seasons for the currently highlighted team, if cached.
    #[must_use]
    pub fn highlighted_team_history(&self) -> Option<&[ChampionshipHistoryEntry]> {
        let idx = self.teams_table.selected().unwrap_or(0);
        let team = self.teams.get(idx)?;
        let season = self.active_season_year()?;
        let key = team_history_key(&team.name, &self.selected_category, season);
        self.team_history.get(&key).map(Vec::as_slice)
    }

    /// Returns `true` when a background championship history fetch is in flight for the selected team.
    #[must_use]
    pub fn is_loading_highlighted_team_history(&self) -> bool {
        let idx = self.teams_table.selected().unwrap_or(0);
        let Some(team) = self.teams.get(idx) else {
            return false;
        };
        let Some(season) = self.active_season_year() else {
            return false;
        };
        let key = team_history_key(&team.name, &self.selected_category, season);
        self.pending_team_history.contains(&key)
    }

    fn capture_nav_snapshot(&self) -> NavSnapshot {
        let selected_row = match self.active_tab {
            Tab::Live => self.live_table.selected(),
            Tab::Standings => self.standings_table.selected(),
            Tab::Calendar => match &self.calendar_drill {
                CalendarDrill::List => self.calendar_table.selected(),
                CalendarDrill::Event { .. } => self.event_sessions_table.selected(),
                CalendarDrill::Session { .. } => self.session_table.selected(),
            },
            Tab::Riders => self.riders_table.selected(),
            Tab::Teams => self.teams_table.selected(),
        };
        NavSnapshot {
            active_tab: self.active_tab,
            standings_kind: self.standings_kind,
            calendar_drill: self.calendar_drill.clone(),
            selected_season: self.selected_season,
            resolved_season_year: self.resolved_season_year,
            selected_category: self.selected_category.clone(),
            selected_row,
        }
    }

    /// Jumps to a cross-view [`NavTarget`] (pushing the current screen onto [`Self::nav_history`]),
    /// returning `true` when a background data fetch is needed.
    pub fn navigate_to(&mut self, target: NavTarget) -> bool {
        const MAX_HISTORY: usize = 32;
        let snapshot = self.capture_nav_snapshot();
        if self.nav_history.len() >= MAX_HISTORY {
            self.nav_history.remove(0);
        }
        self.nav_history.push(snapshot);

        if self.supports_native_hd_images() {
            self.needs_clear = true;
        }
        self.hovered_action = None;
        self.reset_details_scroll();
        self.needs_redraw = true;

        match target {
            NavTarget::CalendarEvent {
                event_query,
                season,
                category,
            } => {
                self.active_tab = Tab::Calendar;
                self.calendar_drill = CalendarDrill::Event {
                    event_query: Some(event_query),
                };
                if let Some(y) = season {
                    self.selected_season = Some(y);
                    self.resolved_season_year = Some(y);
                    self.categories.clear();
                }
                if let Some(cat) = category {
                    self.selected_category = cat;
                }
                self.event_sessions_table.select(Some(0));
                self.pending_select = None;
                true
            }
            NavTarget::Rider {
                name,
                season,
                category,
            } => {
                self.active_tab = Tab::Riders;
                if let Some(y) = season {
                    self.selected_season = Some(y);
                    self.resolved_season_year = Some(y);
                    self.categories.clear();
                }
                if let Some(cat) = category {
                    self.selected_category = cat;
                }
                self.pending_select = Some(PendingSelect::RiderName(name));
                true
            }
            NavTarget::Team {
                name,
                season,
                category,
            } => {
                self.active_tab = Tab::Teams;
                if let Some(y) = season {
                    self.selected_season = Some(y);
                    self.resolved_season_year = Some(y);
                    self.categories.clear();
                }
                if let Some(cat) = category {
                    self.selected_category = cat;
                }
                self.pending_select = Some(PendingSelect::TeamName(name));
                true
            }
            NavTarget::Standings {
                kind,
                season,
                category,
                highlight_name,
            } => {
                self.active_tab = Tab::Standings;
                self.standings_kind = kind;
                self.standings = None;
                self.standings_table.select(None);
                self.selected_season = Some(season);
                self.resolved_season_year = Some(season);
                self.categories.clear();
                self.selected_category = category;
                self.pending_select = Some(PendingSelect::StandingName(highlight_name));
                true
            }
        }
    }

    /// Pops the top [`NavSnapshot`] from [`Self::nav_history`] and restores the previous view,
    /// returning `true` when a background data fetch is needed.
    pub fn navigate_back(&mut self) -> bool {
        let Some(prev) = self.nav_history.pop() else {
            return false;
        };
        if self.supports_native_hd_images() {
            self.needs_clear = true;
        }
        let season_changed = self.selected_season != prev.selected_season;
        self.active_tab = prev.active_tab;
        self.standings_kind = prev.standings_kind;
        self.calendar_drill = prev.calendar_drill;
        self.selected_season = prev.selected_season;
        self.resolved_season_year = prev.resolved_season_year;
        self.selected_category = prev.selected_category;
        if season_changed {
            self.categories.clear();
        }
        self.pending_select = prev.selected_row.map(PendingSelect::RowIndex);
        if let Some(idx) = prev.selected_row {
            let _ = self.select_table_row(idx);
        }
        self.hovered_action = None;
        self.reset_details_scroll();
        self.needs_redraw = true;
        true
    }

    /// Returns the logical row index of the currently mouse-hovered row in the active table, if any.
    #[must_use]
    pub const fn hovered_table_row(&self) -> Option<usize> {
        match self.hovered_action {
            Some(HitAction::SelectTableRow(idx)) => Some(idx),
            _ => None,
        }
    }

    /// Directly selects a Standings sub-tab (`Riders`, `BMW M Award`, `Teams`, `Constructors`),
    /// returning `true` if a new data fetch is needed.
    pub fn select_sub_tab(&mut self, kind: StandingsKind) -> bool {
        if self.active_tab != Tab::Standings || self.standings_kind == kind {
            return false;
        }
        self.pending_select = None;
        self.standings_kind = kind;
        self.standings = None;
        self.standings_table.select(None);
        self.reset_details_scroll();
        self.needs_redraw = true;
        true
    }

    /// Selects a specific logical row in the currently active main table.
    pub fn select_table_row(&mut self, logical_idx: usize) -> bool {
        let len = self.active_table_len();
        if logical_idx >= len {
            return false;
        }
        let state = self.active_table_state_mut();
        let changed = state.selected() != Some(logical_idx);
        state.select(Some(logical_idx));
        self.on_selection_changed(changed);
        if changed {
            self.needs_redraw = true;
        }
        changed
    }

    /// Applies a Crossterm [`MouseEvent`] against [`Self::hit_map`] (`btop`/`htop`-style clicks,
    /// double-click drill-down, right-click back/close, and contextual left/right wheel scrolling).
    pub fn apply_mouse_event(&mut self, event: MouseEvent) -> MouseOutcome {
        match event.kind {
            MouseEventKind::Down(MouseButton::Right) => {
                let cmd = if self.show_help {
                    TuiCommand::ToggleHelp
                } else if self.show_circuit_zoom {
                    TuiCommand::ToggleCircuitZoom
                } else {
                    TuiCommand::NavBack
                };
                MouseOutcome {
                    needs_fetch: self.apply_command(cmd),
                    open_external: false,
                }
            }
            MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                if self.show_help || self.show_circuit_zoom {
                    return MouseOutcome::default();
                }
                let is_up = matches!(event.kind, MouseEventKind::ScrollUp);
                let cmd = match self.hit_map.scroll_target(event.column, event.row) {
                    ScrollTarget::Details => {
                        if is_up {
                            TuiCommand::ScrollDetailsUp
                        } else {
                            TuiCommand::ScrollDetailsDown
                        }
                    }
                    ScrollTarget::Table => {
                        if is_up {
                            TuiCommand::MoveUp
                        } else {
                            TuiCommand::MoveDown
                        }
                    }
                    ScrollTarget::None => return MouseOutcome::default(),
                };
                MouseOutcome {
                    needs_fetch: self.apply_command(cmd),
                    open_external: false,
                }
            }
            MouseEventKind::Down(MouseButton::Left) => {
                self.handle_left_click(event.column, event.row)
            }
            MouseEventKind::Moved => {
                self.update_mouse_hover(event.column, event.row);
                MouseOutcome::default()
            }
            _ => MouseOutcome::default(),
        }
    }

    fn update_mouse_hover(&mut self, col: u16, row: u16) {
        let (next_hover, next_shape) = if self.show_help || self.show_circuit_zoom {
            let pos = ratatui::layout::Position::new(col, row);
            if self
                .hit_map
                .active_popup()
                .is_some_and(|r| !r.contains(pos))
            {
                (None, PointerShape::Pointer)
            } else if let Some((action @ HitAction::Command(_), _)) =
                self.hit_map.resolve_click(col, row)
            {
                (Some(action), PointerShape::Pointer)
            } else {
                (None, PointerShape::Default)
            }
        } else {
            match self.hit_map.resolve_click(col, row) {
                Some((action, _)) => (Some(action), PointerShape::Pointer),
                None => (None, PointerShape::Default),
            }
        };

        self.pointer_shape = next_shape;
        if next_hover != self.hovered_action {
            self.hovered_action = next_hover;
            self.needs_redraw = true;
        }
    }

    fn handle_left_click(&mut self, col: u16, row: u16) -> MouseOutcome {
        const DOUBLE_CLICK_MS: u64 = 450;

        if self.show_help || self.show_circuit_zoom {
            let pos = ratatui::layout::Position::new(col, row);
            if self
                .hit_map
                .active_popup()
                .is_some_and(|r| !r.contains(pos))
            {
                let cmd = if self.show_help {
                    TuiCommand::ToggleHelp
                } else {
                    TuiCommand::ToggleCircuitZoom
                };
                return MouseOutcome {
                    needs_fetch: self.apply_command(cmd),
                    open_external: false,
                };
            }
            if let Some((HitAction::Command(cmd), _)) = self.hit_map.resolve_click(col, row) {
                return MouseOutcome {
                    needs_fetch: self.apply_command(cmd),
                    open_external: cmd == TuiCommand::OpenVisualExternally,
                };
            }
            return MouseOutcome::default();
        }

        let Some((action, drillable)) = self.hit_map.resolve_click(col, row) else {
            return MouseOutcome::default();
        };

        match action {
            HitAction::Command(cmd) => {
                self.last_row_click = None;
                MouseOutcome {
                    needs_fetch: self.apply_command(cmd),
                    open_external: cmd == TuiCommand::OpenVisualExternally,
                }
            }
            HitAction::SelectSubTab(kind) => {
                self.last_row_click = None;
                MouseOutcome {
                    needs_fetch: self.select_sub_tab(kind),
                    open_external: false,
                }
            }
            HitAction::Navigate(idx) => {
                self.last_row_click = None;
                let needs_fetch = self
                    .hit_map
                    .nav_target(idx)
                    .cloned()
                    .is_some_and(|target| self.navigate_to(target));
                MouseOutcome {
                    needs_fetch,
                    open_external: false,
                }
            }
            HitAction::SelectTableRow(logical_idx) => {
                let is_double = drillable
                    && self.last_row_click.as_ref().is_some_and(|prev| {
                        prev.tab == self.active_tab
                            && prev.drill == self.calendar_drill
                            && prev.row == logical_idx
                            && prev.at.elapsed() <= Duration::from_millis(DOUBLE_CLICK_MS)
                    });
                let _ = self.select_table_row(logical_idx);
                if is_double {
                    self.last_row_click = None;
                    MouseOutcome {
                        needs_fetch: self.apply_command(TuiCommand::Enter),
                        open_external: false,
                    }
                } else {
                    self.last_row_click = Some(LastRowClick {
                        tab: self.active_tab,
                        drill: self.calendar_drill.clone(),
                        row: logical_idx,
                        at: Instant::now(),
                    });
                    MouseOutcome::default()
                }
            }
        }
    }

    /// Resets the `Details & Visuals` vertical scroll position back to the top.
    pub const fn reset_details_scroll(&mut self) {
        self.details_scroll = 0;
        self.details_max_scroll = 0;
    }

    const fn on_selection_changed(&mut self, changed: bool) {
        if changed {
            self.reset_details_scroll();
        }
    }

    fn scroll_details(&mut self, delta: i16) {
        let step = delta.unsigned_abs();
        self.details_scroll = if delta < 0 {
            self.details_scroll.saturating_sub(step)
        } else {
            self.details_scroll
                .saturating_add(step)
                .min(self.details_max_scroll)
        };
    }

    fn active_table_len(&self) -> usize {
        match self.active_tab {
            Tab::Live => self.live.as_ref().map_or(0, |s| s.riders.len()),
            Tab::Standings => match &self.standings {
                Some(StandingsData::Riders(s)) => s.rows.len(),
                Some(StandingsData::BmwAward(s)) => s.rows.len(),
                Some(StandingsData::Teams(s) | StandingsData::Constructors(s)) => s.rows.len(),
                None => 0,
            },
            Tab::Calendar => match &self.calendar_drill {
                CalendarDrill::List => self.calendar_events.len(),
                CalendarDrill::Event { .. } => {
                    self.event_detail.as_ref().map_or(0, |d| d.sessions.len())
                }
                CalendarDrill::Session { .. } => self
                    .session_classification
                    .as_ref()
                    .map_or(0, |c| c.rows.len()),
            },
            Tab::Riders => self.riders.len(),
            Tab::Teams => self.teams.len(),
        }
    }

    fn active_table_state_mut(&mut self) -> &mut TableState {
        match self.active_tab {
            Tab::Live => &mut self.live_table,
            Tab::Standings => &mut self.standings_table,
            Tab::Calendar => match &self.calendar_drill {
                CalendarDrill::List => &mut self.calendar_table,
                CalendarDrill::Event { .. } => &mut self.event_sessions_table,
                CalendarDrill::Session { .. } => &mut self.session_table,
            },
            Tab::Riders => &mut self.riders_table,
            Tab::Teams => &mut self.teams_table,
        }
    }

    fn move_selection(&mut self, delta: isize) -> bool {
        let len = self.active_table_len();
        if len == 0 {
            let state = self.active_table_state_mut();
            let changed = state.selected().is_some();
            state.select(None);
            return changed;
        }
        let state = self.active_table_state_mut();
        let prev = state.selected();
        let current = prev.unwrap_or(0);
        let next = if delta < 0 {
            current.saturating_sub(delta.unsigned_abs())
        } else {
            (current + delta.unsigned_abs()).min(len - 1)
        };
        state.select(Some(next));
        prev != Some(next)
    }

    fn select_edge(&mut self, top: bool) -> bool {
        let len = self.active_table_len();
        let state = self.active_table_state_mut();
        let prev = state.selected();
        let next = if len == 0 {
            None
        } else if top {
            Some(0)
        } else {
            Some(len - 1)
        };
        state.select(next);
        prev != next
    }

    fn cycle_sub_tab(&mut self, delta: i8) -> bool {
        const ORDER: [StandingsKind; 4] = [
            StandingsKind::Riders,
            StandingsKind::BmwAward,
            StandingsKind::Teams,
            StandingsKind::Constructors,
        ];
        if self.active_tab != Tab::Standings {
            return false;
        }
        let idx = ORDER
            .iter()
            .position(|k| *k == self.standings_kind)
            .unwrap_or(0);
        let next_idx = if delta > 0 {
            (idx + 1) % ORDER.len()
        } else {
            (idx + ORDER.len() - 1) % ORDER.len()
        };
        self.standings_kind = ORDER[next_idx];
        self.standings = None;
        self.standings_table.select(None);
        true
    }

    fn handle_enter(&mut self) -> bool {
        if self.active_tab != Tab::Calendar {
            return false;
        }
        match &self.calendar_drill {
            CalendarDrill::List => {
                let idx = self.calendar_table.selected().unwrap_or(0);
                if let Some(ev) = self.calendar_events.get(idx) {
                    self.calendar_drill = CalendarDrill::Event {
                        event_query: Some(ev.short_name.clone()),
                    };
                    self.event_sessions_table.select(Some(0));
                    return true;
                }
                false
            }
            CalendarDrill::Event { event_query } => {
                let idx = self.event_sessions_table.selected().unwrap_or(0);
                if let Some(detail) = &self.event_detail
                    && let Some(session) = detail.sessions.get(idx)
                {
                    let ev_q = event_query
                        .clone()
                        .or_else(|| Some(detail.event.short_name.clone()));
                    self.calendar_drill = CalendarDrill::Session {
                        session_query: session.short_label.clone(),
                        event_query: ev_q,
                    };
                    self.session_table.select(Some(0));
                    return true;
                }
                false
            }
            CalendarDrill::Session { .. } => false,
        }
    }

    fn handle_back(&mut self) -> bool {
        if self.active_tab != Tab::Calendar {
            return false;
        }
        match &self.calendar_drill {
            CalendarDrill::Session { event_query, .. } => {
                self.calendar_drill = CalendarDrill::Event {
                    event_query: event_query.clone(),
                };
                self.event_detail.is_none()
            }
            CalendarDrill::Event { .. } => {
                self.calendar_drill = CalendarDrill::List;
                self.calendar_events.is_empty()
            }
            CalendarDrill::List => false,
        }
    }

    /// Steps through available seasons (`delta = 1` moves to an older season because
    /// MotoGP seasons are ordered newest-first; `delta = -1` moves to a newer season).
    ///
    /// Disabled on [`Tab::Live`], which is locked to the active/latest live session.
    fn step_season(&mut self, delta: isize) -> bool {
        if self.active_tab == Tab::Live {
            self.show_info(self.locale.t(gpterm_core::TextKey::InfoLiveLocked));
            return false;
        }
        if self.seasons.is_empty() {
            return false;
        }
        let current_year = self.selected_season.or(self.resolved_season_year);
        let current_idx = current_year
            .and_then(|y| self.seasons.iter().position(|s| s.year == y))
            .unwrap_or(0);
        let next_idx = if delta < 0 {
            current_idx.saturating_sub(delta.unsigned_abs())
        } else {
            (current_idx + delta.unsigned_abs()).min(self.seasons.len() - 1)
        };
        if next_idx == current_idx && self.selected_season.is_some() {
            return false;
        }
        let next_year = self.seasons[next_idx].year;
        self.selected_season = Some(next_year);
        self.resolved_season_year = Some(next_year);
        // Clear previous season's category list (e.g., 2027 only lists MotoGP™) so the newly
        // selected season fetches its own categories and never blocks `c` cycling.
        // Keep the current table rows visible until the new season payload arrives (avoiding
        // blank intermediate frames); stale rows are cleared cleanly if the fetch errors.
        self.categories.clear();
        if self.active_tab == Tab::Calendar {
            self.calendar_drill = CalendarDrill::List;
            self.event_detail = None;
            self.session_classification = None;
        }
        true
    }

    fn cycle_category(&mut self) -> bool {
        if self.active_tab == Tab::Live {
            self.show_info(self.locale.t(gpterm_core::TextKey::InfoLiveLocked));
            return false;
        }
        if self.active_tab == Tab::Calendar && matches!(self.calendar_drill, CalendarDrill::List) {
            self.show_info(
                self.locale
                    .t(gpterm_core::TextKey::InfoCalendarCategoryLocked),
            );
            return false;
        }
        let candidates: Vec<String> = if self.categories.is_empty() {
            vec!["motogp".to_owned(), "moto2".to_owned(), "moto3".to_owned()]
        } else {
            self.categories.iter().map(|c| c.name.clone()).collect()
        };
        if candidates.len() <= 1 {
            if let Some(only) = candidates.first()
                && normalize_cat(only) != normalize_cat(&self.selected_category)
            {
                self.selected_category.clone_from(only);
                if self.active_tab == Tab::Standings {
                    self.standings = None;
                    self.standings_table.select(None);
                }
                return true;
            }
            let only_cat = candidates
                .first()
                .map_or("MotoGP", String::as_str)
                .replace('™', "");
            let season_str = self
                .active_season_year()
                .map_or_else(String::new, |y| format!(" ({y})"));
            self.show_info(format!(
                "{}: {only_cat}{season_str}",
                self.locale.t(gpterm_core::TextKey::InfoOnlyOneCategory)
            ));
            return false;
        }
        let current_norm = normalize_cat(&self.selected_category);
        let idx = candidates
            .iter()
            .position(|c| normalize_cat(c) == current_norm)
            .unwrap_or(0);
        let next = &candidates[(idx + 1) % candidates.len()];
        if normalize_cat(next) == current_norm {
            return false;
        }
        self.selected_category.clone_from(next);
        if self.active_tab == Tab::Standings {
            self.standings = None;
            self.standings_table.select(None);
        }
        true
    }
}

fn normalize_cat(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

/// Asynchronous messages sent from background service/image tasks back to the TUI event loop.
enum BgMessage {
    Metadata {
        seasons: Vec<Season>,
        season_year: Option<SeasonYear>,
        categories: Vec<Category>,
    },
    Categories {
        season_year: SeasonYear,
        categories: Vec<Category>,
    },
    CategoriesFailed {
        season_year: SeasonYear,
    },
    Live {
        generation: u64,
        result: Result<Box<LiveTimingSnapshot>, String>,
    },
    Standings {
        generation: u64,
        result: Result<StandingsData, String>,
    },
    Calendar {
        generation: u64,
        result: Result<(Season, Vec<EventSummary>), String>,
    },
    EventDetail {
        generation: u64,
        result: Result<EventDetail, String>,
    },
    SessionClassification {
        generation: u64,
        result: Result<SessionClassification, String>,
    },
    Riders {
        generation: u64,
        result: Result<(SeasonYear, Vec<RiderProfile>), String>,
    },
    Teams {
        generation: u64,
        result: Result<(SeasonYear, String, Vec<TeamProfile>), String>,
    },
    ImageDecoded {
        url: String,
        result: Result<DynamicImage, String>,
    },
    RiderHistory {
        key: (u64, u16),
        result: Result<Vec<ChampionshipHistoryEntry>, String>,
    },
    TeamHistory {
        key: (String, String, u16),
        result: Result<Vec<ChampionshipHistoryEntry>, String>,
    },
    ExternalOpenResult(Result<(), String>),
}

/// Launches the interactive Ratatui TUI on the current terminal and runs until the user quits.
pub async fn run_tui<C>(service: MotoGpService<C>, options: TuiOptions) -> TuiResult<()>
where
    C: MotoGpClient + Clone + 'static,
{
    // Probe terminal graphics protocol BEFORE entering raw mode / alternate screen.
    let picker = detect_image_picker(options.show_images);
    let poll_interval = Duration::from_millis(options.poll_interval_ms.max(1_000));

    let enable_mouse = options.enable_mouse;
    let mut guard = TerminalGuard::enter_with_mouse(enable_mouse)?;
    let mut app = TuiApp::new(options);
    app.use_braille_circuits = picker
        .as_ref()
        .is_none_or(|p| p.protocol_type() == ProtocolType::Halfblocks);
    app.graphics_protocol = graphics_protocol_label(picker.as_ref().map(Picker::protocol_type));

    let (tx, mut rx) = mpsc::unbounded_channel::<BgMessage>();

    // `--refresh` applies ONLY to the initial startup fetches so subsequent tab clicks
    // and 3s Live polls use the disk cache normally (preserving `--offline` if configured).
    let initial_service = service.clone();
    let service = if service.policy() == CachePolicy::ForceRefresh {
        service.with_policy(CachePolicy::Normal)
    } else {
        service
    };

    let mut active_fetch_handle: Option<JoinHandle<()>> = None;
    let mut loaded_categories_season = app.selected_season;
    spawn_metadata_fetch(&initial_service, app.selected_season, tx.clone());
    replace_active_fetch(
        &mut active_fetch_handle,
        trigger_active_fetch(
            &mut app,
            &initial_service,
            &tx,
            &mut loaded_categories_season,
        ),
    );

    let mut last_live_poll = Instant::now();
    let mut last_live_second = i64::MIN;
    let mut event_stream = EventStream::new();
    let mut tick = tokio::time::interval(Duration::from_millis(250));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let shutdown = wait_for_shutdown_signal();
    tokio::pin!(shutdown);

    loop {
        sync_frame_state(
            &mut app,
            &service,
            &tx,
            &mut rx,
            picker.as_ref(),
            &mut active_fetch_handle,
            &mut loaded_categories_season,
            &mut last_live_second,
        );

        if app.take_needs_redraw() {
            let full_clear = app.take_needs_clear();
            guard.draw_frame(full_clear, |frame| views::render(frame, &mut app))?;
        }
        if enable_mouse {
            guard.set_pointer_shape(app.pointer_shape)?;
        }
        if app.should_quit {
            break;
        }

        let continue_loop = step_tui_events(
            &mut app,
            &service,
            &tx,
            &mut rx,
            picker.as_ref(),
            poll_interval,
            &mut event_stream,
            &mut tick,
            shutdown.as_mut(),
            &mut last_live_poll,
            &mut active_fetch_handle,
            &mut loaded_categories_season,
        )
        .await?;
        if !continue_loop {
            break;
        }
    }

    drop(event_stream);
    if let Some(handle) = active_fetch_handle.take() {
        handle.abort();
    }

    Ok(())
}

#[allow(clippy::too_many_arguments)]
async fn step_tui_events<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    rx: &mut mpsc::UnboundedReceiver<BgMessage>,
    picker: Option<&Picker>,
    poll_interval: Duration,
    event_stream: &mut EventStream,
    tick: &mut tokio::time::Interval,
    shutdown: std::pin::Pin<&mut impl std::future::Future<Output = ()>>,
    last_live_poll: &mut Instant,
    active_fetch_handle: &mut Option<JoinHandle<()>>,
    loaded_categories_season: &mut Option<SeasonYear>,
) -> TuiResult<bool>
where
    C: MotoGpClient + Clone + 'static,
{
    tokio::select! {
        biased;
        () = shutdown => {
            app.should_quit = true;
            return Ok(false);
        }
        maybe_ev = event_stream.next() => {
            let Some(ev_res) = maybe_ev else {
                return Ok(false);
            };
            let triggered_fetch = handle_terminal_event_burst(
                ev_res?,
                app,
                service,
                tx,
                last_live_poll,
                active_fetch_handle,
                loaded_categories_season,
            )?;
            if app.should_quit {
                return Ok(false);
            }
            if triggered_fetch {
                coalesce_bg_response(
                    app,
                    service,
                    tx,
                    rx,
                    picker,
                    active_fetch_handle,
                    loaded_categories_season,
                )
                .await;
            }
        }
        Some(msg) = rx.recv() => {
            if handle_bg_message(app, msg, picker, loaded_categories_season) {
                replace_active_fetch(
                    active_fetch_handle,
                    trigger_active_fetch(app, service, tx, loaded_categories_season),
                );
            }
        }
        _ = tick.tick() => {
            maybe_trigger_live_poll(
                app,
                service,
                tx,
                poll_interval,
                last_live_poll,
                active_fetch_handle,
                loaded_categories_season,
            );
        }
    }
    Ok(true)
}

/// Resolves when the OS requests graceful termination (`Ctrl+C` everywhere, plus `SIGTERM` and
/// `SIGHUP` on Unix/macOS/BSD) so [`TerminalGuard::drop`] always restores the terminal cleanly.
async fn wait_for_shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};

        let mut sigterm = signal(SignalKind::terminate()).ok();
        let mut sighup = signal(SignalKind::hangup()).ok();
        let term_fut = async {
            match sigterm.as_mut() {
                Some(s) => {
                    let _ = s.recv().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        let hup_fut = async {
            match sighup.as_mut() {
                Some(s) => {
                    let _ = s.recv().await;
                }
                None => std::future::pending::<()>().await,
            }
        };
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            () = term_fut => {}
            () = hup_fut => {}
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Brief coalesce window (12ms) so instant local disk-cache hits resolve in a single
/// smooth incremental frame without flashing an intermediate "Loading..." state.
async fn coalesce_bg_response<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    rx: &mut mpsc::UnboundedReceiver<BgMessage>,
    picker: Option<&Picker>,
    active_fetch_handle: &mut Option<JoinHandle<()>>,
    loaded_categories_season: &mut Option<SeasonYear>,
) where
    C: MotoGpClient + Clone + 'static,
{
    if let Ok(Some(msg)) = tokio::time::timeout(Duration::from_millis(12), rx.recv()).await
        && handle_bg_message(app, msg, picker, loaded_categories_season)
    {
        replace_active_fetch(
            active_fetch_handle,
            trigger_active_fetch(app, service, tx, loaded_categories_season),
        );
    }
}

fn maybe_trigger_live_poll<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    poll_interval: Duration,
    last_live_poll: &mut Instant,
    active_fetch_handle: &mut Option<JoinHandle<()>>,
    loaded_categories_season: &mut Option<SeasonYear>,
) where
    C: MotoGpClient + Clone + 'static,
{
    if app.active_tab == Tab::Live
        && app.is_live_polling_active()
        && !app.is_loading
        && last_live_poll.elapsed() >= poll_interval
    {
        *last_live_poll = Instant::now();
        replace_active_fetch(
            active_fetch_handle,
            trigger_active_fetch(app, service, tx, loaded_categories_season),
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn sync_frame_state<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    rx: &mut mpsc::UnboundedReceiver<BgMessage>,
    picker: Option<&Picker>,
    active_fetch_handle: &mut Option<JoinHandle<()>>,
    loaded_categories_season: &mut Option<SeasonYear>,
    last_live_second: &mut i64,
) where
    C: MotoGpClient + Clone + 'static,
{
    if let Some(active_picker) = picker {
        maybe_spawn_image_fetch(app, service, tx, active_picker);
    }
    maybe_spawn_history_fetch(app, service, tx);

    if let Some(year) = app.selected_season.or(app.resolved_season_year)
        && *loaded_categories_season != Some(year)
    {
        *loaded_categories_season = Some(year);
        spawn_categories_fetch(service, year, tx.clone());
    }

    // Drain all ready background messages BEFORE drawing so completed fetches/images
    // appear immediately on the current frame.
    let mut needs_refetch = false;
    while let Ok(msg) = rx.try_recv() {
        if handle_bg_message(app, msg, picker, loaded_categories_season) {
            needs_refetch = true;
        }
    }
    if needs_refetch {
        replace_active_fetch(
            active_fetch_handle,
            trigger_active_fetch(app, service, tx, loaded_categories_season),
        );
    }

    if app.dev_mode {
        let traces = service.tracer().snapshot();
        if traces != app.request_traces {
            app.request_traces = traces;
            app.mark_dirty();
        }
    }

    if app.expire_info_banner() {
        app.mark_dirty();
    }

    if let Some(sec) = app.next_countdown_second(*last_live_second) {
        *last_live_second = sec;
        app.mark_dirty();
    }
}

fn replace_active_fetch(slot: &mut Option<JoinHandle<()>>, next: JoinHandle<()>) {
    if let Some(prev) = slot.replace(next) {
        prev.abort();
    }
}

/// Drains the first event yielded by [`EventStream`] plus up to 15 already-queued events using
/// non-blocking `crossterm::event::poll(Duration::ZERO)`.
///
/// IMPORTANT: Never poll `event_stream.next().now_or_never()` here — `now_or_never()` passes a
/// no-op waker that `crossterm::event::EventStream` caches in its background reader thread,
/// silently discarding Tokio's real waker and stalling every subsequent input until the 250ms tick.
#[allow(clippy::too_many_arguments)]
fn handle_terminal_event_burst<C>(
    first_event: Event,
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    last_live_poll: &mut Instant,
    active_fetch_handle: &mut Option<JoinHandle<()>>,
    loaded_categories_season: &mut Option<SeasonYear>,
) -> TuiResult<bool>
where
    C: MotoGpClient + Clone + 'static,
{
    let mut current = first_event;
    for idx in 0..16 {
        let prev_zoom = app.show_circuit_zoom;
        let prev_help = app.show_help;
        let triggered_fetch = handle_single_terminal_event(
            &current,
            app,
            service,
            tx,
            last_live_poll,
            active_fetch_handle,
            loaded_categories_season,
        );
        let popup_toggled = app.show_circuit_zoom != prev_zoom || app.show_help != prev_help;
        if app.should_quit || triggered_fetch || popup_toggled {
            return Ok(triggered_fetch);
        }
        if idx + 1 >= 16 || !event::poll(Duration::ZERO)? {
            break;
        }
        current = event::read()?;
    }
    Ok(false)
}

fn handle_single_terminal_event<C>(
    ev: &Event,
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    last_live_poll: &mut Instant,
    active_fetch_handle: &mut Option<JoinHandle<()>>,
    loaded_categories_season: &mut Option<SeasonYear>,
) -> bool
where
    C: MotoGpClient + Clone + 'static,
{
    match ev {
        Event::Resize(_, _) => {
            app.mark_dirty();
            false
        }
        Event::Key(key) => {
            let Some(cmd) = map_key_event(*key, app.show_help, app.show_circuit_zoom) else {
                return false;
            };
            if cmd == TuiCommand::OpenVisualExternally
                && let Some(url) = app.openable_visual_url().map(str::to_owned)
            {
                app.last_error = None;
                app.mark_dirty();
                spawn_external_visual_open(service, url, tx);
            }
            let needs_fetch = app.apply_command(cmd);
            if !app.should_quit && needs_fetch {
                replace_active_fetch(
                    active_fetch_handle,
                    trigger_active_fetch(app, service, tx, loaded_categories_season),
                );
                if app.active_tab == Tab::Live {
                    *last_live_poll = Instant::now();
                }
                return true;
            }
            false
        }
        Event::Mouse(mouse) => {
            let outcome = app.apply_mouse_event(*mouse);
            if outcome.open_external
                && let Some(url) = app.openable_visual_url().map(str::to_owned)
            {
                app.last_error = None;
                app.mark_dirty();
                spawn_external_visual_open(service, url, tx);
            }
            if !app.should_quit && outcome.needs_fetch {
                replace_active_fetch(
                    active_fetch_handle,
                    trigger_active_fetch(app, service, tx, loaded_categories_season),
                );
                if app.active_tab == Tab::Live {
                    *last_live_poll = Instant::now();
                }
                return true;
            }
            false
        }
        _ => false,
    }
}

fn spawn_metadata_fetch<C>(
    service: &MotoGpService<C>,
    season_year: Option<SeasonYear>,
    tx: mpsc::UnboundedSender<BgMessage>,
) where
    C: MotoGpClient + Clone + 'static,
{
    let svc = service.clone();
    tokio::spawn(async move {
        let Ok(seasons) = svc.seasons().await else {
            return;
        };
        let target = season_year
            .and_then(|y| seasons.iter().find(|s| s.year == y).cloned())
            .or_else(|| seasons.iter().find(|s| s.is_current).cloned())
            .or_else(|| seasons.first().cloned());
        let resolved_year = target.as_ref().map(|s| s.year);
        let categories = if let Some(season) = target {
            svc.categories(&season).await.unwrap_or_default()
        } else {
            Vec::new()
        };
        let _ = tx.send(BgMessage::Metadata {
            seasons,
            season_year: resolved_year,
            categories,
        });
    });
}

fn spawn_categories_fetch<C>(
    service: &MotoGpService<C>,
    season_year: SeasonYear,
    tx: mpsc::UnboundedSender<BgMessage>,
) where
    C: MotoGpClient + Clone + 'static,
{
    let svc = service.clone();
    tokio::spawn(async move {
        let Ok(season) = svc.resolve_season(Some(season_year)).await else {
            let _ = tx.send(BgMessage::CategoriesFailed { season_year });
            return;
        };
        let Ok(categories) = svc.categories(&season).await else {
            let _ = tx.send(BgMessage::CategoriesFailed { season_year });
            return;
        };
        let _ = tx.send(BgMessage::Categories {
            season_year,
            categories,
        });
    });
}

fn trigger_active_fetch<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    loaded_categories_season: &mut Option<SeasonYear>,
) -> JoinHandle<()>
where
    C: MotoGpClient + Clone + 'static,
{
    app.fetch_generation = app.fetch_generation.wrapping_add(1);
    let generation = app.fetch_generation;
    app.is_loading = true;
    app.last_error = None;
    app.mark_dirty();

    let force_refresh = app.take_force_refresh();
    let svc = if force_refresh && service.policy() != CachePolicy::OfflineOnly {
        service.with_policy(CachePolicy::ForceRefresh)
    } else {
        service.clone()
    };

    if force_refresh {
        if app.seasons.is_empty() {
            spawn_metadata_fetch(&svc, app.selected_season, tx.clone());
        }
        if app.categories.is_empty() {
            *loaded_categories_season = None;
        }
    }

    let tx = tx.clone();
    let season = app.selected_season;
    let category = app.selected_category.clone();

    match app.active_tab {
        Tab::Live => tokio::spawn(async move {
            let result = svc
                .live_timing()
                .await
                .map(Box::new)
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::Live { generation, result });
        }),
        Tab::Standings => {
            spawn_standings_fetch(svc, tx, generation, app.standings_kind, season, category)
        }
        Tab::Calendar => spawn_calendar_fetch(
            svc,
            tx,
            generation,
            app.calendar_drill.clone(),
            app.include_tests,
            season,
            category,
        ),
        Tab::Riders => tokio::spawn(async move {
            let result = svc
                .riders(season, Some(&category))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::Riders { generation, result });
        }),
        Tab::Teams => tokio::spawn(async move {
            let result = svc
                .teams(season, Some(&category))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::Teams { generation, result });
        }),
    }
}

fn spawn_standings_fetch<C>(
    svc: MotoGpService<C>,
    tx: mpsc::UnboundedSender<BgMessage>,
    generation: u64,
    kind: StandingsKind,
    season: Option<SeasonYear>,
    category: String,
) -> JoinHandle<()>
where
    C: MotoGpClient + Clone + 'static,
{
    tokio::spawn(async move {
        let result = match kind {
            StandingsKind::Riders => svc
                .rider_standings(season, Some(&category))
                .await
                .map(StandingsData::Riders),
            StandingsKind::BmwAward => svc
                .bmw_award_standings(season)
                .await
                .map(StandingsData::BmwAward),
            StandingsKind::Teams => svc
                .team_standings(season, Some(&category))
                .await
                .map(StandingsData::Teams),
            StandingsKind::Constructors => svc
                .constructor_standings(season, Some(&category))
                .await
                .map(StandingsData::Constructors),
        }
        .map_err(|e| e.to_string());
        let _ = tx.send(BgMessage::Standings { generation, result });
    })
}

fn spawn_calendar_fetch<C>(
    svc: MotoGpService<C>,
    tx: mpsc::UnboundedSender<BgMessage>,
    generation: u64,
    drill: CalendarDrill,
    include_tests: bool,
    season: Option<SeasonYear>,
    category: String,
) -> JoinHandle<()>
where
    C: MotoGpClient + Clone + 'static,
{
    match drill {
        CalendarDrill::List => tokio::spawn(async move {
            let result = svc
                .calendar(season, include_tests)
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::Calendar { generation, result });
        }),
        CalendarDrill::Event { event_query } => tokio::spawn(async move {
            let result = svc
                .event_detail(event_query.as_deref(), season, Some(&category))
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::EventDetail { generation, result });
        }),
        CalendarDrill::Session {
            session_query,
            event_query,
        } => tokio::spawn(async move {
            let result = svc
                .session_classification(
                    &session_query,
                    event_query.as_deref(),
                    season,
                    Some(&category),
                )
                .await
                .map_err(|e| e.to_string());
            let _ = tx.send(BgMessage::SessionClassification { generation, result });
        }),
    }
}

fn maybe_spawn_image_fetch<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
    _picker: &Picker,
) where
    C: MotoGpClient + Clone + 'static,
{
    if !app.show_images {
        return;
    }
    let Some(url) = app.current_image_url().map(str::to_owned) else {
        return;
    };
    if app.has_cached_image(&url)
        || app.pending_images.contains(&url)
        || app.failed_images.contains(&url)
    {
        return;
    }

    app.pending_images.insert(url.clone());
    let svc = service.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        let fetched = svc.fetch_asset_cached(&url).await;
        let result = match fetched {
            Ok(asset) => {
                let url_for_decode = url.clone();
                tokio::task::spawn_blocking(move || {
                    decode_image_bytes(
                        &asset.bytes,
                        asset.content_type.as_deref(),
                        Some(&url_for_decode),
                    )
                    .map_err(|e| e.to_string())
                })
                .await
                .unwrap_or_else(|e| Err(e.to_string()))
            }
            Err(err) => Err(err.to_string()),
        };
        let _ = tx.send(BgMessage::ImageDecoded { url, result });
    });
}

fn spawn_external_visual_open<C>(
    service: &MotoGpService<C>,
    url: String,
    tx: &mpsc::UnboundedSender<BgMessage>,
) where
    C: MotoGpClient + Clone + 'static,
{
    let svc = service.clone();
    let tx = tx.clone();
    tokio::spawn(async move {
        let result = match svc.fetch_asset_file_cached(&url).await {
            Ok(path) => tokio::task::spawn_blocking(move || open_file_in_system_viewer(&path))
                .await
                .unwrap_or_else(|e| Err(crate::error::TuiError::ExternalViewer(e.to_string())))
                .map_err(|e| e.to_string()),
            Err(err) => Err(err.to_string()),
        };
        let _ = tx.send(BgMessage::ExternalOpenResult(result));
    });
}

fn maybe_spawn_history_fetch<C>(
    app: &mut TuiApp,
    service: &MotoGpService<C>,
    tx: &mpsc::UnboundedSender<BgMessage>,
) where
    C: MotoGpClient + Clone + 'static,
{
    let Some(season) = app.active_season_year() else {
        return;
    };
    match app.active_tab {
        Tab::Riders => {
            let idx = app.riders_table.selected().unwrap_or(0);
            let Some(legacy_id) = app.riders.get(idx).and_then(|r| r.legacy_id) else {
                return;
            };
            let key = (legacy_id, season.value());
            if app.rider_history.contains_key(&key)
                || app.pending_rider_history.contains(&key)
                || app.failed_rider_history.contains(&key)
            {
                return;
            }
            app.pending_rider_history.insert(key);
            let svc = service.clone();
            let tx = tx.clone();
            tokio::spawn(async move {
                let result = svc
                    .rider_championship_history(legacy_id, season, 3)
                    .await
                    .map_err(|e| e.to_string());
                let _ = tx.send(BgMessage::RiderHistory { key, result });
            });
        }
        Tab::Teams => {
            let idx = app.teams_table.selected().unwrap_or(0);
            let Some((team_name, team_legacy_id)) =
                app.teams.get(idx).map(|t| (t.name.clone(), t.legacy_id))
            else {
                return;
            };
            let category = app.selected_category.clone();
            let key = team_history_key(&team_name, &category, season);
            if app.team_history.contains_key(&key)
                || app.pending_team_history.contains(&key)
                || app.failed_team_history.contains(&key)
            {
                return;
            }
            app.pending_team_history.insert(key.clone());
            let svc = service.clone();
            let tx = tx.clone();
            tokio::spawn(async move {
                let result = svc
                    .team_championship_history(
                        &team_name,
                        team_legacy_id,
                        Some(&category),
                        season,
                        3,
                    )
                    .await
                    .map_err(|e| e.to_string());
                let _ = tx.send(BgMessage::TeamHistory { key, result });
            });
        }
        _ => {}
    }
}

#[allow(clippy::too_many_lines)]
fn handle_bg_message(
    app: &mut TuiApp,
    msg: BgMessage,
    picker: Option<&Picker>,
    loaded_categories_season: &mut Option<SeasonYear>,
) -> bool {
    match msg {
        BgMessage::Metadata {
            seasons,
            season_year,
            categories,
        } => {
            let has_categories = !categories.is_empty();
            apply_metadata(app, seasons, season_year, categories);
            if has_categories && season_year.is_some() {
                *loaded_categories_season = season_year;
            }
            return app.reconcile_selected_category() && app.active_tab_uses_category();
        }
        BgMessage::Categories {
            season_year,
            categories,
        } => {
            let active_year = app.selected_season.or(app.resolved_season_year);
            if active_year == Some(season_year) && !categories.is_empty() {
                app.categories = categories;
                app.mark_dirty();
                return app.reconcile_selected_category() && app.active_tab_uses_category();
            }
        }
        BgMessage::CategoriesFailed { season_year } => {
            // Retain `loaded_categories_season` so `sync_frame_state` does not spin in an
            // immediate 100% CPU retry loop under `--offline` or network outages.
            // Pressing `r` (`Refresh`) or stepping seasons resets `loaded_categories_season`.
            debug!(
                %season_year,
                "categories fetch failed; awaiting explicit Refresh or season switch"
            );
        }
        BgMessage::Live { generation, result } => {
            apply_fetch_result(app, generation, result, |a, snapshot| {
                let snapshot = *snapshot;
                let fallback = a.live_table.selected().unwrap_or(0);
                let idx =
                    resolve_pending_index(a.pending_select.take(), snapshot.riders.len(), |_| None)
                        .unwrap_or(fallback)
                        .min(snapshot.riders.len().saturating_sub(1));
                a.live_table
                    .select((!snapshot.riders.is_empty()).then_some(idx));
                a.live = Some(snapshot);
            });
        }
        BgMessage::Standings { generation, result } => {
            apply_fetch_result_with_clear(
                app,
                generation,
                result,
                |a| {
                    a.standings = None;
                    a.standings_table.select(None);
                    a.pending_select = None;
                },
                |a, data| {
                    a.resolved_season_year = Some(match &data {
                        StandingsData::Riders(s) => s.season_year,
                        StandingsData::BmwAward(s) => s.season_year,
                        StandingsData::Teams(s) | StandingsData::Constructors(s) => s.season_year,
                    });
                    let pending = a.pending_select.take();
                    let target_idx = match &data {
                        StandingsData::Riders(s) => {
                            resolve_pending_index(pending, s.rows.len(), |name| {
                                s.rows
                                    .iter()
                                    .position(|r| names_match_fuzzy(&r.rider_name, name))
                            })
                        }
                        StandingsData::BmwAward(s) => {
                            resolve_pending_index(pending, s.rows.len(), |name| {
                                s.rows
                                    .iter()
                                    .position(|r| names_match_fuzzy(&r.rider_name, name))
                            })
                        }
                        StandingsData::Teams(g) | StandingsData::Constructors(g) => {
                            resolve_pending_index(pending, g.rows.len(), |name| {
                                g.rows.iter().position(|r| names_match_fuzzy(&r.name, name))
                            })
                        }
                    };
                    a.standings = Some(data);
                    let len = a.active_table_len();
                    a.standings_table
                        .select((len > 0).then_some(target_idx.unwrap_or(0)));
                },
            );
        }
        BgMessage::Calendar { generation, result } => {
            apply_fetch_result_with_clear(
                app,
                generation,
                result,
                |a| {
                    a.calendar_events.clear();
                    a.calendar_table.select(None);
                    a.pending_select = None;
                },
                |a, (season, events)| {
                    a.resolved_season_year = Some(season.year);
                    let idx =
                        resolve_pending_index(a.pending_select.take(), events.len(), |_| None)
                            .unwrap_or(0);
                    a.calendar_table.select((!events.is_empty()).then_some(idx));
                    a.calendar_events = events;
                },
            );
        }
        BgMessage::EventDetail { generation, result } => {
            apply_fetch_result(app, generation, result, |a, detail| {
                a.resolved_season_year = Some(detail.season_year);
                let idx =
                    resolve_pending_index(a.pending_select.take(), detail.sessions.len(), |_| None)
                        .unwrap_or(0);
                a.event_sessions_table
                    .select((!detail.sessions.is_empty()).then_some(idx));
                a.event_detail = Some(detail);
            });
        }
        BgMessage::SessionClassification { generation, result } => {
            apply_fetch_result(app, generation, result, |a, cls| {
                a.resolved_season_year = Some(cls.season_year);
                let idx = resolve_pending_index(a.pending_select.take(), cls.rows.len(), |_| None)
                    .unwrap_or(0);
                a.session_table
                    .select((!cls.rows.is_empty()).then_some(idx));
                a.session_classification = Some(cls);
            });
        }
        BgMessage::Riders { generation, result } => {
            apply_fetch_result_with_clear(
                app,
                generation,
                result,
                |a| {
                    a.riders.clear();
                    a.riders_table.select(None);
                    a.pending_select = None;
                },
                |a, (year, riders)| {
                    a.resolved_season_year = Some(year);
                    let pending = a.pending_select.take();
                    let missing_name = match &pending {
                        Some(PendingSelect::RiderName(n)) => Some(n.clone()),
                        _ => None,
                    };
                    let matched = resolve_pending_index(pending, riders.len(), |name| {
                        riders
                            .iter()
                            .position(|r| names_match_fuzzy(&r.full_name, name))
                    });
                    if matched.is_none()
                        && let Some(target) = missing_name
                    {
                        a.show_info(format!(
                            "{} {year}: {target}",
                            a.locale.t(gpterm_core::TextKey::InfoRiderNotInSeason)
                        ));
                    }
                    let idx = matched.unwrap_or(0);
                    a.riders_table.select((!riders.is_empty()).then_some(idx));
                    a.riders = riders;
                },
            );
        }
        BgMessage::Teams { generation, result } => {
            apply_fetch_result_with_clear(
                app,
                generation,
                result,
                |a| {
                    a.teams.clear();
                    a.teams_table.select(None);
                    a.pending_select = None;
                },
                |a, (year, _cat, teams)| {
                    a.resolved_season_year = Some(year);
                    let pending = a.pending_select.take();
                    let missing_name = match &pending {
                        Some(PendingSelect::TeamName(n)) => Some(n.clone()),
                        _ => None,
                    };
                    let matched = resolve_pending_index(pending, teams.len(), |name| {
                        teams.iter().position(|t| names_match_fuzzy(&t.name, name))
                    });
                    if matched.is_none()
                        && let Some(target) = missing_name
                    {
                        a.show_info(format!(
                            "{} {year}: {target}",
                            a.locale.t(gpterm_core::TextKey::InfoTeamNotInSeason)
                        ));
                    }
                    let idx = matched.unwrap_or(0);
                    a.teams_table.select((!teams.is_empty()).then_some(idx));
                    a.teams = teams;
                },
            );
        }
        BgMessage::ImageDecoded { url, result } => apply_decoded_image(app, url, result, picker),
        BgMessage::RiderHistory { key, result } => {
            app.pending_rider_history.remove(&key);
            match result {
                Ok(entries) => {
                    app.failed_rider_history.remove(&key);
                    app.rider_history.insert(key, entries);
                }
                Err(err) => {
                    debug!(?key, %err, "transient rider history error; omitting cache entry");
                    app.failed_rider_history.insert(key);
                }
            }
            app.mark_dirty();
        }
        BgMessage::TeamHistory { key, result } => {
            app.pending_team_history.remove(&key);
            match result {
                Ok(entries) => {
                    app.failed_team_history.remove(&key);
                    app.team_history.insert(key, entries);
                }
                Err(err) => {
                    debug!(?key, %err, "transient team history error; omitting cache entry");
                    app.failed_team_history.insert(key);
                }
            }
            app.mark_dirty();
        }
        BgMessage::ExternalOpenResult(Err(err)) => {
            app.last_error = Some(err);
            app.mark_dirty();
        }
        BgMessage::ExternalOpenResult(Ok(())) => {
            if app.last_error.take().is_some() {
                app.mark_dirty();
            }
        }
    }
    false
}

fn team_history_key(team_name: &str, category: &str, season: SeasonYear) -> (String, String, u16) {
    (
        team_name.trim().to_ascii_lowercase(),
        normalize_cat(category),
        season.value(),
    )
}

fn resolve_pending_index<F>(
    pending: Option<PendingSelect>,
    len: usize,
    find_by_name: F,
) -> Option<usize>
where
    F: FnOnce(&str) -> Option<usize>,
{
    if len == 0 {
        return None;
    }
    match pending? {
        PendingSelect::RowIndex(idx) => Some(idx.min(len - 1)),
        PendingSelect::RiderName(name)
        | PendingSelect::TeamName(name)
        | PendingSelect::StandingName(name) => find_by_name(&name),
    }
}

/// Case-insensitive, punctuation- and accent-resilient name matcher used when cross-linking
/// riders or teams across Live Timing, Standings, Riders, and Teams views.
#[must_use]
pub fn names_match_fuzzy(candidate: &str, query: &str) -> bool {
    let a = fold_name(candidate);
    let b = fold_name(query);
    if a.is_empty() || b.is_empty() {
        return false;
    }
    if a == b || a.contains(&b) || b.contains(&a) {
        return true;
    }
    // Handle abbreviated Live/Timing names like "M. Marquez" vs "Marc Marquez"
    let a_tokens: Vec<&str> = a.split_whitespace().collect();
    let b_tokens: Vec<&str> = b.split_whitespace().collect();
    if let (Some(a_last), Some(b_last)) = (a_tokens.last(), b_tokens.last())
        && a_last == b_last
        && a_last.len() >= 3
        && let (Some(a_first), Some(b_first)) = (a_tokens.first(), b_tokens.first())
        && a_first.chars().next() == b_first.chars().next()
    {
        return true;
    }
    // Sponsor-tolerant team token overlap (>= 2 shared meaningful words)
    let shared = a_tokens
        .iter()
        .filter(|t| t.len() >= 3 && b_tokens.contains(t))
        .count();
    shared >= 2
}

fn fold_name(raw: &str) -> String {
    raw.chars()
        .map(|c| match c {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'À' | 'Á' | 'Â' | 'Ã' | 'Ä' => 'a',
            'è' | 'é' | 'ê' | 'ë' | 'È' | 'É' | 'Ê' | 'Ë' => 'e',
            'ì' | 'í' | 'î' | 'ï' | 'Ì' | 'Í' | 'Î' | 'Ï' => 'i',
            'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' => 'o',
            'ù' | 'ú' | 'û' | 'ü' | 'Ù' | 'Ú' | 'Û' | 'Ü' => 'u',
            'ñ' | 'Ñ' => 'n',
            'ç' | 'Ç' => 'c',
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            _ => ' ',
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn apply_metadata(
    app: &mut TuiApp,
    seasons: Vec<Season>,
    season_year: Option<SeasonYear>,
    categories: Vec<Category>,
) {
    if app.resolved_season_year.is_none() {
        app.resolved_season_year = seasons
            .iter()
            .find(|s| s.is_current)
            .or_else(|| seasons.first())
            .map(|s| s.year);
    }
    app.seasons = seasons;
    let active_year = app.selected_season.or(app.resolved_season_year);
    if !categories.is_empty() && (season_year.is_none() || active_year == season_year) {
        app.categories = categories;
    }
    app.mark_dirty();
}

fn apply_fetch_result<T>(
    app: &mut TuiApp,
    generation: u64,
    result: Result<T, String>,
    on_ok: impl FnOnce(&mut TuiApp, T),
) {
    apply_fetch_result_with_clear(app, generation, result, |_| {}, on_ok);
}

fn apply_fetch_result_with_clear<T>(
    app: &mut TuiApp,
    generation: u64,
    result: Result<T, String>,
    on_err: impl FnOnce(&mut TuiApp),
    on_ok: impl FnOnce(&mut TuiApp, T),
) {
    if generation != app.fetch_generation {
        return;
    }
    app.is_loading = false;
    app.mark_dirty();
    match result {
        Ok(value) => {
            on_ok(app, value);
            app.last_error = None;
        }
        Err(err) => {
            on_err(app);
            app.last_error = Some(err);
        }
    }
}

fn apply_decoded_image(
    app: &mut TuiApp,
    url: String,
    result: Result<DynamicImage, String>,
    picker: Option<&Picker>,
) {
    app.pending_images.remove(&url);
    match result {
        Ok(dyn_img) => {
            app.cache_decoded_image(url, dyn_img, picker);
            app.mark_dirty();
        }
        Err(err) => {
            debug!(%url, %err, "visual asset could not be decoded for TUI panel");
            app.failed_images.insert(url);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn out_of_order_async_responses_and_transient_history_errors_are_handled_safely() {
        let mut app = TuiApp::new(TuiOptions::default());
        app.active_tab = Tab::Riders;
        app.resolved_season_year = Some(SeasonYear::new(2026));
        let mut loaded_cat_season = Some(SeasonYear::new(2026));

        // Generation 1 (2025) spawned, then user steps to Generation 2 (2026); Gen 2 arrives BEFORE Gen 1
        app.fetch_generation = 2;
        handle_bg_message(
            &mut app,
            BgMessage::Riders {
                generation: 2,
                result: Ok((SeasonYear::new(2026), vec![])),
            },
            None,
            &mut loaded_cat_season,
        );
        assert_eq!(app.resolved_season_year, Some(SeasonYear::new(2026)));

        // Stale Generation 1 arrives late with an error -> MUST NOT overwrite 2026 state or set last_error
        handle_bg_message(
            &mut app,
            BgMessage::Riders {
                generation: 1,
                result: Err("stale timeout".to_owned()),
            },
            None,
            &mut loaded_cat_season,
        );
        assert_eq!(app.resolved_season_year, Some(SeasonYear::new(2026)));
        assert_eq!(app.last_error, None);

        // Transient error on rider history MUST NOT cache empty Vec (which would mislabel a champion as "Rookie")
        let key = (8093_u64, 2026_u16);
        app.pending_rider_history.insert(key);
        handle_bg_message(
            &mut app,
            BgMessage::RiderHistory {
                key,
                result: Err("HTTP 503".to_owned()),
            },
            None,
            &mut loaded_cat_season,
        );
        assert!(!app.pending_rider_history.contains(&key));
        assert!(
            !app.rider_history.contains_key(&key),
            "transient history error must not be cached as empty rookie history"
        );
        assert!(app.failed_rider_history.contains(&key));

        // Failed categories fetch MUST retain `loaded_categories_season` so `sync_frame_state`
        // does not hot-loop in `--offline` or network-down mode (only `r` Refresh / season switch retries).
        handle_bg_message(
            &mut app,
            BgMessage::CategoriesFailed {
                season_year: SeasonYear::new(2026),
            },
            None,
            &mut loaded_cat_season,
        );
        assert_eq!(loaded_cat_season, Some(SeasonYear::new(2026)));

        // Metadata with categories records `loaded_categories_season` to skip a duplicate startup fetch.
        let mut startup_cat_season = None;
        handle_bg_message(
            &mut app,
            BgMessage::Metadata {
                seasons: vec![],
                season_year: Some(SeasonYear::new(2026)),
                categories: vec![Category {
                    id: gpterm_api::CategoryUuid::new("cat-mgp"),
                    name: "MotoGP™".to_owned(),
                    legacy_id: Some(3),
                }],
            },
            None,
            &mut startup_cat_season,
        );
        assert_eq!(startup_cat_season, Some(SeasonYear::new(2026)));

        // Mouse sub-tab click (`select_sub_tab`) clears any abandoned `pending_select`.
        app.active_tab = Tab::Standings;
        app.standings_kind = StandingsKind::Riders;
        app.pending_select = Some(PendingSelect::StandingName("Marc MARQUEZ".to_owned()));
        assert!(app.select_sub_tab(StandingsKind::Teams));
        assert!(app.pending_select.is_none());

        // Explicit `r` Refresh clears failed caches and arms one-shot ForceRefresh
        app.failed_images
            .insert("https://photos.motogp.com/fail.png".to_owned());
        assert!(app.apply_command(TuiCommand::Refresh));
        assert!(app.failed_images.is_empty());
        assert!(app.failed_rider_history.is_empty());
        assert!(app.take_force_refresh());
        assert!(!app.take_force_refresh());
    }
}

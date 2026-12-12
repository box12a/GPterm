//! Ratatui view renderers for all GPterm tabs, detail/weather panels, and help overlay.

pub mod calendar;
pub mod circuit_zoom;
pub mod help;
pub mod live;
pub mod riders;
pub mod standings;
pub mod teams;

use gpterm_core::{
    ChampionshipHistoryEntry, DualTimeDisplay, Locale, NonClassifiedGroup, RequestSource, RgbColor,
    StandingsKind, TextKey, TrackWeather, country_iso2, flag_emoji_from_iso,
};
use image::GenericImageView;
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, Borders, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState, Tabs, Wrap,
};
use ratatui_image::{FilterType, Resize, StatefulImage};

use crate::app::{BrailleRenderKind, CalendarDrill, Tab, TuiApp};
use crate::images::PhotoCrop;
use crate::input::{HitAction, NavTarget, TuiCommand};

/// Minimum terminal width required to show the adaptive right-hand detail/visual/weather panel.
pub const SIDE_PANEL_MIN_WIDTH: u16 = 110;

/// Uniform horizontal spacing (in cells) between adjacent table columns.
pub const TABLE_COL_SPACING: u16 = 2;

/// Smooth halo-free bilinear scaling used for high-resolution vector circuit maps so they
/// fill zoomed terminal viewports cleanly without `Lanczos3` ringing artifacts.
const HD_CIRCUIT_RESIZE: Resize = Resize::Scale(Some(FilterType::Triangle));

/// Smooth halo-free bilinear fit used for raster rider portraits and team photos so low-res
/// photos stay crisp and centered without upscaling artifacts or ringing halos.
const HD_PHOTO_RESIZE: Resize = Resize::Fit(Some(FilterType::Triangle));

/// Renders the entire GPterm TUI frame (header tabs, active view, optional Developer Mode console,
/// footer bar, and optional circuit zoom / help overlays).
pub fn render(frame: &mut Frame<'_>, app: &mut TuiApp) {
    app.hit_map.clear();
    let area = frame.area();
    let show_dev = app.dev_mode && area.height >= 18;
    let chunks = if show_dev {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(8),
                Constraint::Length(7),
                Constraint::Length(2),
            ])
            .split(area)
    } else {
        Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(3),
                Constraint::Min(8),
                Constraint::Length(2),
            ])
            .split(area)
    };

    render_header(frame, chunks[0], app);

    match app.active_tab {
        Tab::Live => live::render(frame, chunks[1], app),
        Tab::Standings => standings::render(frame, chunks[1], app),
        Tab::Calendar => calendar::render(frame, chunks[1], app),
        Tab::Riders => riders::render(frame, chunks[1], app),
        Tab::Teams => teams::render(frame, chunks[1], app),
    }

    if show_dev {
        render_dev_console(frame, chunks[2], app);
        render_footer(frame, chunks[3], app);
    } else {
        render_footer(frame, chunks[2], app);
    }

    if app.show_circuit_zoom {
        circuit_zoom::render(frame, area, app);
    }

    if app.show_help {
        help::render(frame, area, app);
    }
}

fn render_dev_console(frame: &mut Frame<'_>, area: Rect, app: &TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let count = app.request_traces.len();
    let title = format!(
        " {} ({count}) • Graphics: {} ",
        locale.t(TextKey::TitleDevConsole),
        app.graphics_protocol
    );
    let outer = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.cutoff_line())
        .style(theme.base())
        .title(Span::styled(title, theme.cutoff_line()));
    let inner = outer.inner(area);
    frame.render_widget(outer, area);

    let max_rows = usize::from(inner.height);
    if max_rows == 0 {
        return;
    }

    let lines: Vec<Line<'static>> = if app.request_traces.is_empty() {
        vec![Line::from(Span::styled(
            format!("  {}", locale.t(TextKey::MsgNoRequestsYet)),
            theme.muted(),
        ))]
    } else {
        let ep_max_w = inner.width.saturating_sub(33);
        app.request_traces
            .iter()
            .rev()
            .take(max_rows)
            .map(|tr| {
                let status_style = match tr.source {
                    RequestSource::CacheHit => theme.cutoff_line(),
                    RequestSource::HttpOk | RequestSource::HttpNotModified => {
                        Style::new().fg(theme.rgb(crate::theme::TuiTheme::LIVE_GREEN))
                    }
                    RequestSource::StaleFallback => theme.warning_badge(),
                    RequestSource::Error => theme.error_banner(),
                };
                let mut target = format!("{} {}", tr.method, tr.endpoint);
                if let Some(detail) = &tr.detail {
                    target.push_str(" (");
                    target.push_str(detail);
                    target.push(')');
                }
                Line::from(vec![
                    Span::styled(format!(" {} ", tr.timestamp), theme.muted()),
                    Span::styled(
                        format!("{:<10} ", format!("[{}]", tr.status_label)),
                        status_style,
                    ),
                    Span::styled(format!("{:>5}ms  ", tr.duration_ms), theme.muted()),
                    Span::raw(truncate_with_ellipsis(&target, ep_max_w)),
                ])
            })
            .collect()
    };

    frame.render_widget(Paragraph::new(lines).style(theme.base()), inner);
}

fn render_header(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let locale = app.locale;
    let theme = app.theme;

    let labels: Vec<String> = Tab::ALL
        .iter()
        .enumerate()
        .map(|(i, tab)| format!(" {} {} ", i + 1, locale.t(tab.label_key())))
        .collect();

    // Register exact clickable Rect for each top-level tab (matching `.padding("", "")` + `"│"`).
    let tab_y = area.y + 1;
    let max_x = area.x.saturating_add(area.width.saturating_sub(1));
    let mut cur_x = area.x.saturating_add(1);
    for (tab, label) in Tab::ALL.iter().zip(&labels) {
        let w = u16::try_from(Span::raw(label.as_str()).width()).unwrap_or(0);
        if cur_x < max_x && w > 0 {
            let clamped_w = w.min(max_x - cur_x);
            app.hit_map.push_click(
                Rect::new(cur_x, tab_y, clamped_w, 1),
                HitAction::Command(TuiCommand::SelectTab(*tab)),
            );
        }
        cur_x = cur_x.saturating_add(w).saturating_add(1);
    }

    let hovered = app.hovered_action;
    let titles: Vec<Line<'_>> = Tab::ALL
        .iter()
        .zip(labels)
        .map(|(tab, label)| {
            if *tab != app.active_tab
                && hovered == Some(HitAction::Command(TuiCommand::SelectTab(*tab)))
            {
                Line::from(Span::styled(label, theme.hover_item()))
            } else {
                Line::from(label)
            }
        })
        .collect();

    let selected = Tab::ALL
        .iter()
        .position(|t| *t == app.active_tab)
        .unwrap_or(0);

    let dev_suffix = if app.dev_mode { " • DEV" } else { "" };
    let status_suffix = if app.is_loading {
        format!("{dev_suffix} • {}", locale.t(TextKey::StatusLoading))
    } else {
        dev_suffix.to_owned()
    };

    let right_title = match app.active_tab {
        Tab::Live => {
            let live_cat = app
                .live
                .as_ref()
                .map_or("LIVE", |s| s.category.as_str())
                .to_uppercase();
            format!(
                " {live_cat} • {} {} ",
                locale.code().to_uppercase(),
                status_suffix
            )
        }
        Tab::Calendar if matches!(app.calendar_drill, CalendarDrill::List) => {
            let season_label = app
                .resolved_season_year
                .or(app.selected_season)
                .map_or_else(|| "—".to_owned(), |y| y.to_string());
            format!(
                " {season_label} • {} {} ",
                locale.code().to_uppercase(),
                status_suffix
            )
        }
        _ => {
            let season_label = app
                .resolved_season_year
                .or(app.selected_season)
                .map_or_else(|| "—".to_owned(), |y| y.to_string());
            format!(
                " {season_label} • {} • {} {} ",
                app.selected_category.to_uppercase(),
                locale.code().to_uppercase(),
                status_suffix
            )
        }
    };

    let tabs = Tabs::new(titles)
        .select(selected)
        .padding("", "")
        .style(theme.base().patch(theme.inactive_tab()))
        .highlight_style(theme.active_tab())
        .divider(Span::styled("│", theme.muted()))
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme.border())
                .style(theme.base())
                .title(Span::styled(" GPterm ", theme.brand_title()))
                .title_top(Line::from(Span::styled(right_title, theme.muted())).right_aligned()),
        );

    frame.render_widget(tabs, area);
}

/// Returns the contextual bottom keybinding hint tailored strictly to the active tab and view.
pub fn contextual_footer_bar(app: &TuiApp) -> &'static str {
    match (app.locale, app.active_tab, &app.calendar_drill) {
        (Locale::En, Tab::Live, _) if app.auto_refresh => {
            "1-5/Tab Tabs  ↑↓/jk Nav  z Circuit  o HD  r Refresh  Space Auto  L Lang  ? Help  q Quit"
        }
        (Locale::En, Tab::Live, _) => {
            "1-5/Tab Tabs  ↑↓/jk Nav  z Circuit  o HD  r Refresh  Space Manual  L Lang  ? Help  q Quit"
        }
        (Locale::Fr, Tab::Live, _) if app.auto_refresh => {
            "1-5/Tab Onglets  ↑↓/jk Nav  z Circuit  o HD  r Actu  Espace Auto  L Lang  ? Aide  q Quitter"
        }
        (Locale::Fr, Tab::Live, _) => {
            "1-5/Tab Onglets  ↑↓/jk Nav  z Circuit  o HD  r Actu  Espace Manuel  L Lang  ? Aide  q Quitter"
        }
        (Locale::En, Tab::Standings, _) => {
            "1-5/Tab Tabs  ↑↓/jk Nav  ←→/hl Sub  [ Prev Season  ] Next Season  c Cat  r Refresh  L Lang  ? Help  q Quit"
        }
        (Locale::Fr, Tab::Standings, _) => {
            "1-5/Tab Onglets  ↑↓/jk Nav  ←→/hl Sous  [ Saison préc.  ] Saison suiv.  c Cat  r Actu  L Lang  ? Aide  q Quitter"
        }
        (Locale::En, Tab::Calendar, CalendarDrill::List) => {
            "1-5/Tab Tabs  ↑↓/jk Nav  Enter Open  t Tests  [ Prev Season  ] Next Season  r Refresh  L Lang  ? Help  q Quit"
        }
        (Locale::Fr, Tab::Calendar, CalendarDrill::List) => {
            "1-5/Tab Onglets  ↑↓/jk Nav  Entrée Ouvrir  t Essais  [ Saison préc.  ] Saison suiv.  r Actu  L Lang  ? Aide  q Quitter"
        }
        (Locale::En, Tab::Calendar, _) => {
            "1-5/Tab Tabs  ↑↓/jk Nav  Enter Open  Esc Back  z Circuit  o HD  [ Prev Season  ] Next Season  c Cat  r Refresh  L Lang  ? Help  q Quit"
        }
        (Locale::Fr, Tab::Calendar, _) => {
            "1-5/Tab Onglets  ↑↓/jk Nav  Entrée Ouvrir  Échap Retour  z Circuit  o HD  [ Saison préc.  ] Saison suiv.  c Cat  r Actu  L Lang  ? Aide  q Quitter"
        }
        (Locale::En, Tab::Riders | Tab::Teams, _) => {
            "1-5/Tab Tabs  ↑↓/jk Nav  z Zoom  o Photo  [ Prev Season  ] Next Season  c Cat  r Refresh  L Lang  ? Help  q Quit"
        }
        (Locale::Fr, Tab::Riders | Tab::Teams, _) => {
            "1-5/Tab Onglets  ↑↓/jk Nav  z Zoom  o Photo  [ Saison préc.  ] Saison suiv.  c Cat  r Actu  L Lang  ? Aide  q Quitter"
        }
    }
}

#[allow(clippy::too_many_lines)]
fn footer_items(app: &TuiApp) -> &'static [(&'static str, Option<TuiCommand>)] {
    match (app.locale, app.active_tab, &app.calendar_drill) {
        (Locale::En, Tab::Live, _) => &[
            ("1-5/Tab Tabs", None),
            ("↑↓/jk Nav", None),
            ("z Circuit", Some(TuiCommand::ToggleCircuitZoom)),
            ("o HD", Some(TuiCommand::OpenVisualExternally)),
            ("r Refresh", Some(TuiCommand::Refresh)),
            ("Space Auto", Some(TuiCommand::ToggleAutoRefresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Help", Some(TuiCommand::ToggleHelp)),
            ("q Quit", Some(TuiCommand::Quit)),
        ],
        (Locale::Fr, Tab::Live, _) => &[
            ("1-5/Tab Onglets", None),
            ("↑↓/jk Nav", None),
            ("z Circuit", Some(TuiCommand::ToggleCircuitZoom)),
            ("o HD", Some(TuiCommand::OpenVisualExternally)),
            ("r Actu", Some(TuiCommand::Refresh)),
            ("Espace Auto", Some(TuiCommand::ToggleAutoRefresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Aide", Some(TuiCommand::ToggleHelp)),
            ("q Quitter", Some(TuiCommand::Quit)),
        ],
        (Locale::En, Tab::Standings, _) => &[
            ("1-5/Tab Tabs", None),
            ("↑↓/jk Nav", None),
            ("←→/hl Sub", Some(TuiCommand::NextSubTab)),
            ("[ Prev Season", Some(TuiCommand::PrevSeason)),
            ("] Next Season", Some(TuiCommand::NextSeason)),
            ("c Cat", Some(TuiCommand::CycleCategory)),
            ("r Refresh", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Help", Some(TuiCommand::ToggleHelp)),
            ("q Quit", Some(TuiCommand::Quit)),
        ],
        (Locale::Fr, Tab::Standings, _) => &[
            ("1-5/Tab Onglets", None),
            ("↑↓/jk Nav", None),
            ("←→/hl Sous", Some(TuiCommand::NextSubTab)),
            ("[ Saison préc.", Some(TuiCommand::PrevSeason)),
            ("] Saison suiv.", Some(TuiCommand::NextSeason)),
            ("c Cat", Some(TuiCommand::CycleCategory)),
            ("r Actu", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Aide", Some(TuiCommand::ToggleHelp)),
            ("q Quitter", Some(TuiCommand::Quit)),
        ],
        (Locale::En, Tab::Calendar, CalendarDrill::List) => &[
            ("1-5/Tab Tabs", None),
            ("↑↓/jk Nav", None),
            ("Enter Open", Some(TuiCommand::Enter)),
            ("t Tests", Some(TuiCommand::ToggleTests)),
            ("[ Prev Season", Some(TuiCommand::PrevSeason)),
            ("] Next Season", Some(TuiCommand::NextSeason)),
            ("r Refresh", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Help", Some(TuiCommand::ToggleHelp)),
            ("q Quit", Some(TuiCommand::Quit)),
        ],
        (Locale::Fr, Tab::Calendar, CalendarDrill::List) => &[
            ("1-5/Tab Onglets", None),
            ("↑↓/jk Nav", None),
            ("Entrée Ouvrir", Some(TuiCommand::Enter)),
            ("t Essais", Some(TuiCommand::ToggleTests)),
            ("[ Saison préc.", Some(TuiCommand::PrevSeason)),
            ("] Saison suiv.", Some(TuiCommand::NextSeason)),
            ("r Actu", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Aide", Some(TuiCommand::ToggleHelp)),
            ("q Quitter", Some(TuiCommand::Quit)),
        ],
        (Locale::En, Tab::Calendar, _) => &[
            ("1-5/Tab Tabs", None),
            ("↑↓/jk Nav", None),
            ("Enter Open", Some(TuiCommand::Enter)),
            ("Esc Back", Some(TuiCommand::Back)),
            ("z Circuit", Some(TuiCommand::ToggleCircuitZoom)),
            ("o HD", Some(TuiCommand::OpenVisualExternally)),
            ("[ Prev Season", Some(TuiCommand::PrevSeason)),
            ("] Next Season", Some(TuiCommand::NextSeason)),
            ("c Cat", Some(TuiCommand::CycleCategory)),
            ("r Refresh", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Help", Some(TuiCommand::ToggleHelp)),
            ("q Quit", Some(TuiCommand::Quit)),
        ],
        (Locale::Fr, Tab::Calendar, _) => &[
            ("1-5/Tab Onglets", None),
            ("↑↓/jk Nav", None),
            ("Entrée Ouvrir", Some(TuiCommand::Enter)),
            ("Échap Retour", Some(TuiCommand::Back)),
            ("z Circuit", Some(TuiCommand::ToggleCircuitZoom)),
            ("o HD", Some(TuiCommand::OpenVisualExternally)),
            ("[ Saison préc.", Some(TuiCommand::PrevSeason)),
            ("] Saison suiv.", Some(TuiCommand::NextSeason)),
            ("c Cat", Some(TuiCommand::CycleCategory)),
            ("r Actu", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Aide", Some(TuiCommand::ToggleHelp)),
            ("q Quitter", Some(TuiCommand::Quit)),
        ],
        (Locale::En, Tab::Riders | Tab::Teams, _) => &[
            ("1-5/Tab Tabs", None),
            ("↑↓/jk Nav", None),
            ("z Zoom", Some(TuiCommand::ToggleCircuitZoom)),
            ("o Photo", Some(TuiCommand::OpenVisualExternally)),
            ("[ Prev Season", Some(TuiCommand::PrevSeason)),
            ("] Next Season", Some(TuiCommand::NextSeason)),
            ("c Cat", Some(TuiCommand::CycleCategory)),
            ("r Refresh", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Help", Some(TuiCommand::ToggleHelp)),
            ("q Quit", Some(TuiCommand::Quit)),
        ],
        (Locale::Fr, Tab::Riders | Tab::Teams, _) => &[
            ("1-5/Tab Onglets", None),
            ("↑↓/jk Nav", None),
            ("z Zoom", Some(TuiCommand::ToggleCircuitZoom)),
            ("o Photo", Some(TuiCommand::OpenVisualExternally)),
            ("[ Saison préc.", Some(TuiCommand::PrevSeason)),
            ("] Saison suiv.", Some(TuiCommand::NextSeason)),
            ("c Cat", Some(TuiCommand::CycleCategory)),
            ("r Actu", Some(TuiCommand::Refresh)),
            ("L Lang", Some(TuiCommand::ToggleLocale)),
            ("? Aide", Some(TuiCommand::ToggleHelp)),
            ("q Quitter", Some(TuiCommand::Quit)),
        ],
    }
}

fn render_footer(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let theme = app.theme;
    let base_items = footer_items(app);
    let allow_cat = app.can_cycle_category();
    let mut items: Vec<(&'static str, Option<TuiCommand>)> =
        Vec::with_capacity(base_items.len() + 1);
    if app.can_nav_back() {
        items.push((
            app.locale.t(TextKey::FooterNavBack),
            Some(TuiCommand::NavBack),
        ));
    }
    for &(label, cmd) in base_items {
        if !allow_cat && cmd == Some(TuiCommand::CycleCategory) {
            continue;
        }
        let resolved_label = if cmd == Some(TuiCommand::ToggleAutoRefresh) {
            let key = if app.auto_refresh {
                TextKey::FooterAutoRefreshOn
            } else {
                TextKey::FooterAutoRefreshOff
            };
            app.locale.t(key)
        } else {
            label
        };
        items.push((resolved_label, cmd));
    }
    let has_status_row = app.last_error.is_some() || app.active_info_banner().is_some();
    let footer_y = if has_status_row {
        area.y.saturating_add(1)
    } else {
        area.y
    };

    let mut spans = Vec::with_capacity(items.len() * 2 + 1);
    spans.push(Span::raw(" "));
    let max_x = area.x.saturating_add(area.width);
    let mut cur_x = area.x.saturating_add(1);
    let hovered = app.hovered_action;
    for (i, &(label, cmd)) in items.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("  "));
            cur_x = cur_x.saturating_add(2);
        }
        let w = u16::try_from(Span::raw(label).width()).unwrap_or(0);
        let is_hovered = cmd.is_some_and(|a| hovered == Some(HitAction::Command(a)));
        if let Some(action) = cmd
            && cur_x < max_x
            && w > 0
            && footer_y < area.y.saturating_add(area.height)
        {
            let clamped_w = w.min(max_x - cur_x);
            app.hit_map.push_click(
                Rect::new(cur_x, footer_y, clamped_w, 1),
                HitAction::Command(action),
            );
        }
        let style = if is_hovered {
            theme.hover_item()
        } else if cmd == Some(TuiCommand::ToggleAutoRefresh) && !app.auto_refresh {
            theme.manual_refresh_indicator()
        } else {
            theme.muted()
        };
        spans.push(Span::styled(label, style));
        cur_x = cur_x.saturating_add(w);
    }

    let footer_line = Line::from(spans);
    let lines = if let Some(err) = &app.last_error {
        vec![
            Line::from(Span::styled(
                format!(
                    " ! {}",
                    truncate_with_ellipsis(err, area.width.saturating_sub(4))
                ),
                theme.error_banner(),
            )),
            footer_line,
        ]
    } else if let Some(info) = app.active_info_banner() {
        vec![
            Line::from(Span::styled(
                format!(
                    " ℹ {}",
                    truncate_with_ellipsis(info, area.width.saturating_sub(4))
                ),
                theme.cutoff_line(),
            )),
            footer_line,
        ]
    } else {
        vec![footer_line, Line::default()]
    };

    let paragraph = Paragraph::new(lines).style(theme.base());
    frame.render_widget(paragraph, area);
}

/// Splits `area` into `(main_area, Some(side_area))` when terminal width >= [`SIDE_PANEL_MIN_WIDTH`].
pub fn split_main_and_side(area: Rect) -> (Rect, Option<Rect>) {
    if area.width >= SIDE_PANEL_MIN_WIDTH {
        let chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
            .split(area);
        (chunks[0], Some(chunks[1]))
    } else {
        (area, None)
    }
}

/// Resolves exact rendered column widths inside a bordered `Table` using [`TABLE_COL_SPACING`].
pub fn resolve_table_col_widths(table_area: Rect, constraints: &[Constraint]) -> Vec<u16> {
    let inner_width = table_area.width.saturating_sub(2);
    let row_area = Rect::new(0, 0, inner_width, 1);
    Layout::horizontal(constraints)
        .spacing(TABLE_COL_SPACING)
        .split(row_area)
        .iter()
        .map(|r| r.width)
        .collect()
}

/// Truncates `text` cleanly to fit within `max_width` cells, appending `'…'` when clipped
/// and never splitting a two-codepoint Unicode regional-indicator flag emoji in half.
pub fn truncate_with_ellipsis(text: &str, max_width: u16) -> String {
    let limit = usize::from(max_width);
    if limit == 0 {
        return String::new();
    }
    let char_count = text.chars().count();
    if char_count <= limit {
        return text.to_owned();
    }
    if limit == 1 {
        return "…".to_owned();
    }
    let mut truncated = String::new();
    let mut used = 0_usize;
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if is_regional_indicator(ch)
            && let Some(&next) = chars.peek()
            && is_regional_indicator(next)
        {
            if used + 2 > limit - 1 {
                break;
            }
            truncated.push(ch);
            truncated.push(next);
            chars.next();
            used += 2;
            continue;
        }
        if used + 1 > limit - 1 {
            break;
        }
        truncated.push(ch);
        used += 1;
    }
    while truncated.ends_with(' ') && truncated.len() > 1 {
        truncated.pop();
    }
    truncated.push('…');
    truncated
}

const fn is_regional_indicator(c: char) -> bool {
    matches!(c, '\u{1F1E6}'..='\u{1F1FF}')
}

/// Formats an ISO-2 or MotoGP IOC-3 country code into a fixed-width ASCII tag (`"[ES] "`, `"[FR] "`).
pub fn format_country_tag(code: Option<&str>) -> String {
    match code.and_then(country_iso2) {
        Some(iso) => format!("[{iso}] "),
        None => String::new(),
    }
}

/// Formats a country prefix as a Unicode flag emoji (`"🇪🇸 "`) when `emoji_flags` is enabled,
/// falling back gracefully to an ASCII ISO tag (`"[ES] "`) when `--ascii-flags` is active.
pub fn format_country_prefix(
    emoji_flags: bool,
    flag_emoji: Option<&str>,
    code: Option<&str>,
) -> String {
    if emoji_flags {
        if let Some(flag) = flag_emoji.filter(|f| !f.is_empty()) {
            return format!("{flag} ");
        }
        if let Some(flag) = code.and_then(flag_emoji_from_iso) {
            return format!("{flag} ");
        }
    }
    format_country_tag(code)
}

/// Formats a compact, width-safe single-line [`TrackWeather`] summary without emoji variation selectors.
pub fn format_weather_compact(weather: &TrackWeather) -> String {
    let mut parts = Vec::new();
    if let Some(w) = &weather.weather {
        parts.push(w.clone());
    }
    if let Some(t) = &weather.track {
        parts.push(t.clone());
    }
    if let Some(a) = &weather.air_temp {
        parts.push(format!("Air {a}"));
    }
    if let Some(g) = &weather.ground_temp {
        parts.push(format!("Track {g}"));
    }
    if let Some(h) = &weather.humidity {
        parts.push(h.clone());
    }
    parts.join(" • ")
}

/// Renders a visual asset (PNG/JPG/SVG) inside `area` when enabled and decoded, or a clean placeholder.
pub fn render_image_box(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
) {
    render_image_box_with_resize(
        frame,
        area,
        app,
        url,
        fallback_caption,
        HD_CIRCUIT_RESIZE,
        false,
    );
}

fn render_image_box_with_resize(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
    resize: Resize,
    is_zoom_popup: bool,
) {
    if area.height < 3 || area.width < 6 {
        return;
    }
    // Avoid encoding occluded background side-panel graphics while the fullscreen zoom popup is
    // open, which would otherwise re-encode the same `StatefulProtocol` twice per frame.
    if app.show_circuit_zoom && !is_zoom_popup {
        return;
    }
    let theme = app.theme;
    let locale = app.locale;

    if !app.show_images {
        let note = Paragraph::new(Line::from(Span::styled(
            locale.t(TextKey::MsgImagesDisabled),
            theme.muted(),
        )))
        .style(theme.base())
        .wrap(Wrap { trim: true });
        frame.render_widget(note, area);
        return;
    }

    if let Some(asset_url) = url
        && app.images.contains_key(asset_url)
    {
        app.touch_cached_image(asset_url);
        if let Some(proto) = app.images.get_mut(asset_url) {
            let fitted = proto.size_for(
                resize.clone(),
                ratatui::layout::Size::new(area.width, area.height),
            );
            let draw_w = fitted.width.min(area.width);
            let draw_h = fitted.height.min(area.height);
            let draw_x = area.x.saturating_add(area.width.saturating_sub(draw_w) / 2);
            let draw_y = area
                .y
                .saturating_add(area.height.saturating_sub(draw_h) / 2);
            let draw_rect = Rect::new(draw_x, draw_y, draw_w, draw_h);
            let widget = StatefulImage::default().resize(resize);
            frame.render_stateful_widget(widget, draw_rect, proto);
            return;
        }
    }

    let caption = if url.is_some() {
        format!("{fallback_caption} ({})", locale.t(TextKey::StatusLoading))
    } else {
        fallback_caption.to_owned()
    };
    let placeholder = Paragraph::new(Line::from(Span::styled(caption, theme.muted())))
        .style(theme.base())
        .wrap(Wrap { trim: true });
    frame.render_widget(placeholder, area);
}

/// Appends an official-color accent bar at the top of a clean text-terminal profile card.
pub fn push_card_accent_bar(
    details: &mut Vec<Line<'static>>,
    inner_width: u16,
    color: Option<gpterm_core::OfficialColorPair>,
    theme: crate::theme::TuiTheme,
) {
    let bar_w = usize::from(inner_width.saturating_sub(4)).clamp(8, 36);
    details.push(Line::from(Span::styled(
        format!("  {}", "▀".repeat(bar_w)),
        theme.official_accent(color),
    )));
    details.push(Line::default());
}

/// Appends the `[o]` OS image viewer callout and graphics-terminal hint to a clean text-terminal
/// profile card (Riders / Teams).
pub fn push_open_hd_photo_hint(
    details: &mut Vec<Line<'static>>,
    locale: Locale,
    theme: crate::theme::TuiTheme,
) {
    details.push(Line::default());
    details.push(Line::from(vec![
        Span::styled("  [o] ", theme.cutoff_line()),
        Span::styled(locale.t(TextKey::HintOpenHdPhoto), theme.table_header()),
    ]));
    details.push(Line::from(Span::styled(
        format!("  {}", locale.t(TextKey::NoteGraphicsTerminalPhotos)),
        theme.muted(),
    )));
}

/// Renders a photographic visual asset (rider portrait or team picture) using dual-color 2×4
/// Unicode Braille (`fg` + `bg` with adaptive dithering and transparent cutout silhouettes)
/// when operating in Halfblocks fallback mode, or native HD `ratatui-image` pixels on
/// Kitty/Sixel/iTerm2, with an optional compact `(z) Zoom` caption row below.
pub fn render_photo_box(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
    crop: PhotoCrop,
    show_zoom_hint: bool,
) {
    if area.height < 3 || area.width < 6 {
        return;
    }

    let (img_area, hint_area) = if show_zoom_hint && area.height >= 4 && url.is_some() {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3), Constraint::Length(1)])
            .split(area);
        (chunks[0], Some(chunks[1]))
    } else {
        (area, None)
    };

    if app.show_images
        && app.use_braille_circuits
        && let Some(asset_url) = url
        && let Some(lines) =
            app.render_cached_braille(asset_url, img_area, BrailleRenderKind::Photo(crop))
    {
        frame.render_widget(Paragraph::new(lines).style(app.theme.base()), img_area);
    } else {
        render_image_box_with_resize(
            frame,
            img_area,
            app,
            url,
            fallback_caption,
            HD_PHOTO_RESIZE,
            false,
        );
    }

    if url.is_some() {
        app.hit_map
            .push_click(img_area, HitAction::Command(TuiCommand::ToggleCircuitZoom));
    }

    if let Some(hint_rect) = hint_area {
        let zoom_lbl = app.locale.t(TextKey::HintZoom);
        let open_lbl = app.locale.t(TextKey::HintOpenHdVisual);
        let zoom_w = u16::try_from(Span::raw(zoom_lbl).width()).unwrap_or(0);
        let open_w = u16::try_from(Span::raw(open_lbl).width()).unwrap_or(0);
        let zoom_x = hint_rect.x.saturating_add(1);
        let open_x = zoom_x.saturating_add(zoom_w).saturating_add(2);
        let max_x = hint_rect.x.saturating_add(hint_rect.width);
        if zoom_x < max_x && zoom_w > 0 {
            app.hit_map.push_click(
                Rect::new(zoom_x, hint_rect.y, zoom_w.min(max_x - zoom_x), 1),
                HitAction::Command(TuiCommand::ToggleCircuitZoom),
            );
        }
        if open_x < max_x && open_w > 0 {
            app.hit_map.push_click(
                Rect::new(open_x, hint_rect.y, open_w.min(max_x - open_x), 1),
                HitAction::Command(TuiCommand::OpenVisualExternally),
            );
        }
        let zoom_style =
            if app.hovered_action == Some(HitAction::Command(TuiCommand::ToggleCircuitZoom)) {
                app.theme.hover_item()
            } else {
                app.theme.muted()
            };
        let open_style =
            if app.hovered_action == Some(HitAction::Command(TuiCommand::OpenVisualExternally)) {
                app.theme.hover_item()
            } else {
                app.theme.muted()
            };
        let hint = Paragraph::new(Line::from(vec![
            Span::raw(" "),
            Span::styled(zoom_lbl, zoom_style),
            Span::raw("  "),
            Span::styled(open_lbl, open_style),
        ]))
        .style(app.theme.base());
        frame.render_widget(hint, hint_rect);
    }
}

/// Renders a zoomed rider portrait or team photo inside the fullscreen `z` overlay using
/// halo-free bilinear `Resize::Fit` (never upscaling low-resolution raster photos past native
/// pixel dimensions) or dual-color 2×4 Braille on text terminals.
pub(crate) fn render_zoomed_photo_box(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
) {
    if area.height < 3 || area.width < 6 {
        return;
    }
    if app.show_images
        && app.use_braille_circuits
        && let Some(asset_url) = url
        && let Some(lines) =
            app.render_cached_braille(asset_url, area, BrailleRenderKind::Photo(PhotoCrop::Full))
    {
        frame.render_widget(Paragraph::new(lines).style(app.theme.base()), area);
        return;
    }
    render_image_box_with_resize(
        frame,
        area,
        app,
        url,
        fallback_caption,
        HD_PHOTO_RESIZE,
        true,
    );
}

/// Renders a circuit layout using high-resolution colored Unicode Braille (`2×4` subpixels/cell)
/// when operating in Halfblocks mode, or native HD `ratatui-image` pixels on Kitty/Sixel/iTerm2.
pub fn render_circuit_image_box(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
) {
    render_circuit_image_box_inner(frame, area, app, url, fallback_caption, false);
}

/// Renders a zoomed circuit map inside the fullscreen `z` overlay using halo-free bilinear
/// `Resize::Scale` on 1920px SVG rasters (or 2×4 Braille on text terminals).
pub(crate) fn render_zoomed_circuit_image_box(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
) {
    render_circuit_image_box_inner(frame, area, app, url, fallback_caption, true);
}

fn render_circuit_image_box_inner(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
    is_zoom_popup: bool,
) {
    if area.height < 3 || area.width < 6 {
        return;
    }
    if app.show_images
        && app.use_braille_circuits
        && let Some(asset_url) = url
        && let Some(lines) = app.render_cached_braille(asset_url, area, BrailleRenderKind::Circuit)
    {
        frame.render_widget(Paragraph::new(lines).style(app.theme.base()), area);
        return;
    }
    render_image_box_with_resize(
        frame,
        area,
        app,
        url,
        fallback_caption,
        HD_CIRCUIT_RESIZE,
        is_zoom_popup,
    );
}

/// Computes the exact terminal row height occupied by a circuit image inside `width × max_height`
/// so the legend (`■ FL/I1-I3`, `■ Speed Trap`, `(z) (o)`) sits snugly right beneath both native
/// HD pixel images (`Kitty`/`Sixel`/`iTerm2`) and 2×4 Braille maps without empty vertical gaps.
#[must_use]
pub fn compute_circuit_box_height(
    app: &TuiApp,
    url: Option<&str>,
    width: u16,
    max_height: u16,
) -> u16 {
    if max_height <= 3 || width < 6 {
        return max_height;
    }
    if !app.show_images {
        return 3.min(max_height);
    }
    let Some(asset_url) = url else {
        return 2.min(max_height);
    };
    if !app.use_braille_circuits
        && let Some(proto) = app.images.get(asset_url)
    {
        let fitted = proto.size_for(
            HD_CIRCUIT_RESIZE,
            ratatui::layout::Size::new(width, max_height),
        );
        return fitted.height.clamp(3, max_height);
    }
    if let Some(raw) = app.raw_images.get(asset_url) {
        let (img_w, img_h) = raw.dimensions();
        if img_w > 0 && img_h > 0 {
            let cells_h =
                (u64::from(width) * 2 * u64::from(img_h)).div_ceil((u64::from(img_w) * 4).max(1));
            let fitted_h = u16::try_from(cells_h).unwrap_or(max_height);
            return fitted_h.clamp(3, max_height);
        }
    }
    3.min(max_height)
}

/// Renders a circuit layout plus a compact 1-line official marker legend (`FL/I1-I3`, `Speed Trap`, `(z)`).
pub fn render_circuit_with_legend(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    url: Option<&str>,
    fallback_caption: &str,
) {
    render_circuit_with_caption_and_legend(frame, area, app, None, url, fallback_caption);
}

/// Renders a circuit layout, an optional centered circuit name directly underneath the map, and a
/// compact 1-line official marker legend (`FL/I1-I3`, `Speed Trap`, `(z)`, `(o)`) right below it.
pub fn render_circuit_with_caption_and_legend(
    frame: &mut Frame<'_>,
    area: Rect,
    app: &mut TuiApp,
    circuit_title: Option<&str>,
    url: Option<&str>,
    fallback_caption: &str,
) {
    let title_text = circuit_title.map(str::trim).filter(|s| !s.is_empty());
    let min_h = if title_text.is_some() { 5 } else { 4 };
    if area.height < min_h || area.width < 8 {
        render_circuit_image_box(frame, area, app, url, fallback_caption);
        return;
    }

    let (img_area, title_area, legend_area) = if title_text.is_some() {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(3),
                Constraint::Length(1),
                Constraint::Length(1),
            ])
            .split(area);
        (chunks[0], Some(chunks[1]), chunks[2])
    } else {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(3), Constraint::Length(1)])
            .split(area);
        (chunks[0], None, chunks[1])
    };

    render_circuit_image_box(frame, img_area, app, url, fallback_caption);
    app.hit_map
        .push_click(img_area, HitAction::Command(TuiCommand::ToggleCircuitZoom));

    if let (Some(title), Some(t_area)) = (title_text, title_area) {
        let title_line = Line::from(Span::styled(
            truncate_with_ellipsis(title, t_area.width),
            app.theme.table_header(),
        ))
        .centered();
        frame.render_widget(Paragraph::new(title_line).style(app.theme.base()), t_area);
    }

    let locale = app.locale;
    let theme = app.theme;
    let red = Style::new().fg(theme.rgb(RgbColor::new(235, 38, 32)));
    let white = Style::new().fg(theme.rgb(RgbColor::new(245, 245, 245)));
    let finish_lbl = locale.t(TextKey::LegendFinishSectors);
    let speed_lbl = locale.t(TextKey::LegendSpeedTrap);
    let prefix_w = 1
        + 2
        + u16::try_from(Span::raw(finish_lbl).width()).unwrap_or(0)
        + 2
        + 2
        + u16::try_from(Span::raw(speed_lbl).width()).unwrap_or(0);
    let z_x = legend_area.x.saturating_add(prefix_w).saturating_add(2);
    let o_x = z_x.saturating_add(4);
    let max_x = legend_area.x.saturating_add(legend_area.width);
    if z_x < max_x {
        app.hit_map.push_click(
            Rect::new(z_x, legend_area.y, 3_u16.min(max_x - z_x), 1),
            HitAction::Command(TuiCommand::ToggleCircuitZoom),
        );
    }
    if o_x < max_x {
        app.hit_map.push_click(
            Rect::new(o_x, legend_area.y, 3_u16.min(max_x - o_x), 1),
            HitAction::Command(TuiCommand::OpenVisualExternally),
        );
    }
    let z_style = if app.hovered_action == Some(HitAction::Command(TuiCommand::ToggleCircuitZoom)) {
        theme.hover_item()
    } else {
        theme.muted()
    };
    let o_style =
        if app.hovered_action == Some(HitAction::Command(TuiCommand::OpenVisualExternally)) {
            theme.hover_item()
        } else {
            theme.muted()
        };
    let legend = Paragraph::new(Line::from(vec![
        Span::raw(" "),
        Span::styled("■ ", red),
        Span::styled(finish_lbl, theme.muted()),
        Span::raw("  "),
        Span::styled("■ ", white),
        Span::styled(speed_lbl, theme.muted()),
        Span::raw("  "),
        Span::styled("(z)", z_style),
        Span::raw(" "),
        Span::styled("(o)", o_style),
    ]))
    .style(theme.base());
    frame.render_widget(legend, legend_area);
}

/// Partitioned rider row indices separating classified riders from non-classified groups
/// (`DNF`, `NC`, `DNS`, `DSQ`) while preserving deterministic logical selection order.
pub struct GroupedRiderIndices {
    /// Original indices of classified riders in display order.
    pub classified: Vec<usize>,
    /// Non-empty non-classified groups in canonical display order (`DNF`, `NC`, `DNS`, `DSQ`).
    pub groups: Vec<(NonClassifiedGroup, Vec<usize>)>,
    /// Flat logical selection order (`classified` followed by each non-classified group).
    pub logical_order: Vec<usize>,
}

impl GroupedRiderIndices {
    /// Partitions `0..len` using `classify`, preserving relative order within each bucket.
    pub fn partition<F>(len: usize, mut classify: F) -> Self
    where
        F: FnMut(usize) -> Option<NonClassifiedGroup>,
    {
        let mut classified = Vec::with_capacity(len);
        let mut dnf = Vec::new();
        let mut nc = Vec::new();
        let mut dns = Vec::new();
        let mut dsq = Vec::new();

        for idx in 0..len {
            match classify(idx) {
                None => classified.push(idx),
                Some(NonClassifiedGroup::Dnf) => dnf.push(idx),
                Some(NonClassifiedGroup::NotClassified) => nc.push(idx),
                Some(NonClassifiedGroup::Dns) => dns.push(idx),
                Some(NonClassifiedGroup::Dsq) => dsq.push(idx),
            }
        }

        let mut groups = Vec::new();
        for (kind, bucket) in [
            (NonClassifiedGroup::Dnf, dnf),
            (NonClassifiedGroup::NotClassified, nc),
            (NonClassifiedGroup::Dns, dns),
            (NonClassifiedGroup::Dsq, dsq),
        ] {
            if !bucket.is_empty() {
                groups.push((kind, bucket));
            }
        }

        let mut logical_order = Vec::with_capacity(len);
        logical_order.extend_from_slice(&classified);
        for (_, bucket) in &groups {
            logical_order.extend_from_slice(bucket);
        }

        Self {
            classified,
            groups,
            logical_order,
        }
    }
}

/// Applies subtle mouse-hover row styling when `logical_idx` is hovered and not currently selected.
pub fn style_row_hover(
    row: ratatui::widgets::Row<'_>,
    logical_idx: usize,
    selected: Option<usize>,
    hovered: Option<usize>,
    theme: crate::theme::TuiTheme,
    dimmed: bool,
) -> ratatui::widgets::Row<'_> {
    if hovered == Some(logical_idx) && selected != Some(logical_idx) {
        if dimmed {
            row.style(theme.dimmed_row().patch(theme.hover_row()))
        } else {
            row.style(theme.hover_row())
        }
    } else {
        row
    }
}

/// Builds a `visual_row -> Option<logical_row>` lookup vector from `visual_row_of_logical`,
/// leaving non-selectable visual rows (blank spacers, qualifying cutoffs, section headers) as `None`.
#[must_use]
pub fn invert_visual_row_map(
    total_visual_rows: usize,
    visual_row_of_logical: &[usize],
) -> Vec<Option<usize>> {
    let mut map = vec![None; total_visual_rows];
    for (logical_idx, &visual_idx) in visual_row_of_logical.iter().enumerate() {
        if let Some(slot) = map.get_mut(visual_idx) {
            *slot = Some(logical_idx);
        }
    }
    map
}

/// Associates an exact clickable text span inside a `Details & Visuals` [`Paragraph`] with a
/// cross-view navigation target registered in [`crate::input::HitMap`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetailLineLink {
    /// Zero-based index into the logical `lines` slice passed to [`render_scrollable_details_with_links`].
    pub line_idx: usize,
    /// Starting display column offset of the clickable link text within its logical line.
    pub start_col: usize,
    /// Display width (in terminal cells) of the clickable link text.
    pub width: usize,
    /// Destination view and selection payload triggered when the user clicks this link.
    pub target: NavTarget,
}

/// Formats a clickable hyperlink span (`"<label> ↗"`) inside `Details & Visuals`, automatically
/// switching to the hover pill style when the pointer is over `target`.
#[must_use]
pub fn detail_link_span(
    label: impl Into<String>,
    target: &NavTarget,
    app: &TuiApp,
) -> Span<'static> {
    let text = format!("{} ↗", label.into());
    let style = if app.hovered_nav_target() == Some(target) {
        app.theme.hover_item()
    } else {
        app.theme.detail_link()
    };
    Span::styled(text, style)
}

/// Appends a line ending with a clickable [`detail_link_span`] and registers its exact text
/// columns as a [`DetailLineLink`].
pub fn push_detail_link_line(
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
    mut prefix: Vec<Span<'static>>,
    label: impl Into<String>,
    target: NavTarget,
    app: &TuiApp,
) {
    let line_idx = lines.len();
    let start_col: usize = prefix.iter().map(Span::width).sum();
    let link_span = detail_link_span(label, &target, app);
    let width = link_span.width();
    prefix.push(link_span);
    lines.push(Line::from(prefix));
    nav_links.push(DetailLineLink {
        line_idx,
        start_col,
        width,
        target,
    });
}

/// Appends the clickable "Previous Championships" section to a rider or team `Details & Visuals`
/// panel, registering each season row as a [`DetailLineLink`] pointing to `Standings`.
#[allow(clippy::too_many_arguments)]
pub fn format_history_lines(
    entries: Option<&[ChampionshipHistoryEntry]>,
    is_loading: bool,
    empty_key: TextKey,
    kind: StandingsKind,
    highlight_name: &str,
    app: &TuiApp,
    lines: &mut Vec<Line<'static>>,
    nav_links: &mut Vec<DetailLineLink>,
) {
    if !is_loading && entries.is_none() {
        return;
    }

    let locale = app.locale;
    let theme = app.theme;
    lines.push(Line::default());
    lines.push(Line::from(Span::styled(
        locale.t(TextKey::SectionPrevChampionships).to_owned(),
        theme.table_header(),
    )));

    if is_loading {
        lines.push(Line::from(Span::styled(
            format!("  {}", locale.t(TextKey::StatusLoading)),
            theme.muted(),
        )));
        return;
    }

    let Some(list) = entries else {
        return;
    };
    if list.is_empty() {
        lines.push(Line::from(Span::styled(
            format!("  {}", locale.t(empty_key)),
            theme.muted(),
        )));
        return;
    }

    for entry in list {
        let rank_label = entry
            .position
            .map_or_else(|| "NC".to_owned(), |p| format!("P{p}"));
        let points_label = format_history_points(entry.points);
        let target_highlight = entry
            .matched_name
            .clone()
            .filter(|_| matches!(kind, StandingsKind::Teams))
            .unwrap_or_else(|| highlight_name.to_owned());
        let target = NavTarget::Standings {
            kind,
            season: entry.season_year,
            category: entry.category_slug.clone(),
            highlight_name: target_highlight,
        };
        let clean_cat = entry.category_name.replace('™', "");
        let label = if matches!(kind, StandingsKind::Riders) {
            format!(
                "{} • {} • {} ({})",
                entry.season_year, clean_cat, rank_label, points_label
            )
        } else {
            format!("{} • {} ({})", entry.season_year, rank_label, points_label)
        };
        push_detail_link_line(lines, nav_links, vec![Span::raw("  ")], label, target, app);
    }
}

fn format_history_points(points: f64) -> String {
    if points.fract().abs() < 1e-6 {
        format!("{points:.0} pts")
    } else {
        format!("{points:.1} pts")
    }
}

/// Renders scrollable text inside a `Details & Visuals` panel, placing a sleek slim vertical
/// [`Scrollbar`] (`┃` on `│`, no arrows) directly on the right border of `border_area` plus a
/// compact scroll hint (`↓ PgDn / J`, `↑↓ PgUp / PgDn`, `↑ PgUp / K`) whenever content overflows.
pub fn render_scrollable_details(
    frame: &mut Frame<'_>,
    border_area: Rect,
    content_area: Rect,
    app: &mut TuiApp,
    lines: Vec<Line<'static>>,
) {
    render_scrollable_details_with_links(frame, border_area, content_area, app, lines, &[]);
}

/// Renders scrollable text inside a `Details & Visuals` panel and registers any visible
/// [`DetailLineLink`] targets in [`TuiApp::hit_map`] while accounting for line wrapping and scroll
/// offset.
pub fn render_scrollable_details_with_links(
    frame: &mut Frame<'_>,
    border_area: Rect,
    content_area: Rect,
    app: &mut TuiApp,
    lines: Vec<Line<'static>>,
    nav_links: &[DetailLineLink],
) {
    app.hit_map.set_details_panel(border_area);
    if content_area.width == 0 || content_area.height == 0 {
        app.details_max_scroll = 0;
        app.details_scroll = 0;
        return;
    }

    let theme = app.theme;
    let natural_lines = estimate_wrapped_lines(&lines, content_area.width);
    let overflows = natural_lines > usize::from(content_area.height);

    if !overflows {
        app.details_max_scroll = 0;
        app.details_scroll = 0;
        register_detail_links(content_area, &lines, nav_links, 0, &mut app.hit_map);
        let paragraph = Paragraph::new(lines)
            .style(theme.base())
            .wrap(Wrap { trim: true });
        frame.render_widget(paragraph, content_area);
        return;
    }

    let (text_area, hint_area) = if content_area.height >= 4 {
        let chunks = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Min(2), Constraint::Length(1)])
            .split(content_area);
        (chunks[0], Some(chunks[1]))
    } else {
        (content_area, None)
    };

    let total_lines = estimate_wrapped_lines(&lines, text_area.width.max(1));
    let max_scroll = u16::try_from(total_lines.saturating_sub(usize::from(text_area.height)))
        .unwrap_or(u16::MAX);
    app.details_max_scroll = max_scroll;
    app.details_scroll = app.details_scroll.min(max_scroll);

    register_detail_links(
        text_area,
        &lines,
        nav_links,
        app.details_scroll,
        &mut app.hit_map,
    );

    let paragraph = Paragraph::new(lines)
        .style(theme.base())
        .wrap(Wrap { trim: true })
        .scroll((app.details_scroll, 0));
    frame.render_widget(paragraph, text_area);

    // Draw slim scrollbar cleanly onto the right border of `border_area` (matching `text_area` vertical span).
    if border_area.width >= 2 && text_area.height >= 2 {
        let sb_rect = Rect::new(
            border_area.x,
            text_area.y,
            border_area.width,
            text_area.height,
        );
        render_slim_border_scrollbar(
            frame,
            sb_rect,
            usize::from(max_scroll.saturating_add(1)),
            usize::from(app.details_scroll),
            usize::from(text_area.height),
            app,
        );
    }

    if let Some(hint_rect) = hint_area {
        let hint = if app.details_scroll == 0 {
            "↓ PgDn / J"
        } else if app.details_scroll >= max_scroll {
            "↑ PgUp / K"
        } else {
            "↑↓ PgUp / PgDn"
        };
        let hint_line = Line::from(Span::styled(hint, theme.cutoff_line())).right_aligned();
        frame.render_widget(Paragraph::new(hint_line).style(theme.base()), hint_rect);
    }
}

fn leading_whitespace_width(line: &Line<'_>) -> usize {
    let mut count = 0_usize;
    for span in &line.spans {
        for ch in span.content.chars() {
            if ch.is_whitespace() {
                count += 1;
            } else {
                return count;
            }
        }
    }
    count
}

fn register_detail_links(
    text_area: Rect,
    lines: &[Line<'_>],
    nav_links: &[DetailLineLink],
    scroll: u16,
    hit_map: &mut crate::input::HitMap,
) {
    if nav_links.is_empty() || text_area.width == 0 || text_area.height == 0 {
        return;
    }
    let max_w = usize::from(text_area.width.max(1));
    let mut row_starts = Vec::with_capacity(lines.len());
    let mut row_heights = Vec::with_capacity(lines.len());
    let mut leading_ws = Vec::with_capacity(lines.len());
    let mut cursor = 0_usize;
    for line in lines {
        let trim_w = leading_whitespace_width(line);
        let w = line.width().saturating_sub(trim_w);
        let h = if w == 0 { 1 } else { w.div_ceil(max_w) };
        row_starts.push(cursor);
        row_heights.push(h);
        leading_ws.push(trim_w);
        cursor += h;
    }

    let scroll_us = usize::from(scroll);
    let view_end = scroll_us.saturating_add(usize::from(text_area.height));
    for link in nav_links {
        let Some(&line_start_row) = row_starts.get(link.line_idx) else {
            continue;
        };
        if link.width == 0 {
            continue;
        }
        let trim_w = leading_ws.get(link.line_idx).copied().unwrap_or(0);
        let start_col = link.start_col.saturating_sub(trim_w);
        let line_height = row_heights.get(link.line_idx).copied().unwrap_or(1);
        let link_end_col = start_col.saturating_add(link.width);
        for wrap_row in 0..line_height {
            let abs_row = line_start_row.saturating_add(wrap_row);
            if abs_row < scroll_us || abs_row >= view_end {
                continue;
            }
            let row_col_lo = wrap_row.saturating_mul(max_w);
            let row_col_hi = row_col_lo.saturating_add(max_w);
            let seg_lo = start_col.max(row_col_lo);
            let seg_hi = link_end_col.min(row_col_hi);
            if seg_lo >= seg_hi {
                continue;
            }
            let Ok(rel_x) = u16::try_from(seg_lo - row_col_lo) else {
                continue;
            };
            let Ok(rel_y) = u16::try_from(abs_row - scroll_us) else {
                continue;
            };
            let Ok(seg_w) = u16::try_from(seg_hi - seg_lo) else {
                continue;
            };
            let rect = Rect::new(
                text_area.x.saturating_add(rel_x),
                text_area.y.saturating_add(rel_y),
                seg_w.min(text_area.width.saturating_sub(rel_x)),
                1,
            );
            hit_map.push_nav(rect, link.target.clone());
        }
    }
}

/// Renders a slim vertical [`Scrollbar`] (`┃` on `│`, no arrows) directly onto the right border
/// of a bordered [`ratatui::widgets::Table`] whenever `total_rows` exceeds the visible body rows.
pub fn render_table_scrollbar(
    frame: &mut Frame<'_>,
    table_area: Rect,
    total_rows: usize,
    visual_offset: usize,
    app: &TuiApp,
) {
    if table_area.width < 3 || table_area.height <= 3 {
        return;
    }
    // Top border (1) + column header (1) + bottom border (1) = 3 rows of chrome.
    let visible_rows = usize::from(table_area.height.saturating_sub(3));
    if total_rows <= visible_rows || visible_rows == 0 {
        return;
    }
    let max_offset = total_rows.saturating_sub(visible_rows);
    let sb_rect = Rect::new(
        table_area.x,
        table_area.y.saturating_add(2),
        table_area.width,
        table_area.height.saturating_sub(3),
    );
    render_slim_border_scrollbar(
        frame,
        sb_rect,
        max_offset.saturating_add(1),
        visual_offset.min(max_offset),
        visible_rows,
        app,
    );
}

fn render_slim_border_scrollbar(
    frame: &mut Frame<'_>,
    area: Rect,
    content_length: usize,
    position: usize,
    viewport_len: usize,
    app: &TuiApp,
) {
    let mut sb_state = ScrollbarState::new(content_length)
        .position(position)
        .viewport_content_length(viewport_len);
    let scrollbar = Scrollbar::new(ScrollbarOrientation::VerticalRight)
        .begin_symbol(None)
        .end_symbol(None)
        .track_symbol(Some("│"))
        .thumb_symbol("┃")
        .track_style(app.theme.border())
        .thumb_style(app.theme.cutoff_line());
    frame.render_stateful_widget(scrollbar, area, &mut sb_state);
}

fn estimate_wrapped_lines(lines: &[Line<'_>], width: u16) -> usize {
    let max_w = usize::from(width.max(1));
    lines
        .iter()
        .map(|line| {
            let w = line.width();
            if w == 0 { 1 } else { w.div_ceil(max_w) }
        })
        .sum()
}

/// Renders flush-left full-width section headers (`DNF — Did Not Finish ────────`, etc.)
/// over placeholder rows inside a bordered Ratatui [`ratatui::widgets::Table`] that has a 1-line
/// column header, respecting the table's current vertical scroll `visual_offset`.
pub fn render_table_section_headers(
    frame: &mut Frame<'_>,
    table_area: Rect,
    visual_offset: usize,
    section_headers: &[(usize, NonClassifiedGroup)],
    app: &TuiApp,
) {
    if section_headers.is_empty() || table_area.width <= 2 || table_area.height <= 3 {
        return;
    }
    let body_x = table_area.x.saturating_add(1);
    // Border top (1 row) + table column header (1 row) = body starts at y + 2.
    let body_y = table_area.y.saturating_add(2);
    let inner_w = table_area.width.saturating_sub(2);
    let visible_rows = usize::from(table_area.height.saturating_sub(3));

    for &(visual_row, group) in section_headers {
        if visual_row < visual_offset {
            continue;
        }
        let rel = visual_row - visual_offset;
        if rel >= visible_rows {
            continue;
        }
        let Ok(rel_u16) = u16::try_from(rel) else {
            continue;
        };
        let label = app.locale.t(group.header_key());
        let style = app.theme.non_classified_header(group);
        let fitted = truncate_with_ellipsis(label, inner_w);
        let label_w = Span::raw(&fitted).width();
        let rule_len = usize::from(inner_w).saturating_sub(label_w + 1);
        let line = if rule_len > 0 {
            Line::from(vec![
                Span::styled(fitted, style),
                Span::styled(format!(" {}", "─".repeat(rule_len)), app.theme.muted()),
            ])
        } else {
            Line::from(Span::styled(fitted, style))
        };
        let row_rect = Rect::new(body_x, body_y.saturating_add(rel_u16), inner_w, 1);
        frame.render_widget(Paragraph::new(line).style(app.theme.base()), row_rect);
    }
}

/// Builds localized client + circuit local time detail lines for `Details & Visuals` panels,
/// automatically omitting the circuit line when both share the same UTC offset.
pub fn dual_time_detail_lines(app: &TuiApp, dual: &DualTimeDisplay) -> Vec<Line<'static>> {
    let locale = app.locale;
    let theme = app.theme;
    let mut lines = vec![Line::from(vec![
        Span::styled(
            format!("  {}: ", locale.t(TextKey::LabelClientTime)),
            theme.muted(),
        ),
        Span::raw(format!("{} ({})", dual.client_time, dual.client_utc_offset)),
    ])];
    if !dual.same_offset {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::LabelTrackTime)),
                theme.muted(),
            ),
            Span::raw(format!("{} ({})", dual.track_time, dual.track_utc_offset)),
        ]));
    }
    lines
}

/// Builds localized styled lines for a structured [`TrackWeather`] card.
pub fn weather_detail_lines(app: &TuiApp, weather: &TrackWeather) -> Vec<Line<'static>> {
    let locale = app.locale;
    let theme = app.theme;
    let mut lines = Vec::new();

    lines.push(Line::from(Span::styled(
        locale.t(TextKey::WeatherTitle).to_owned(),
        theme.table_header(),
    )));

    if let Some(sky) = &weather.weather {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherSky)),
                theme.muted(),
            ),
            Span::raw(sky.clone()),
        ]));
    }
    if let Some(track) = &weather.track {
        let is_wet = track.to_ascii_lowercase().contains("wet");
        let style = if is_wet {
            theme.warning_badge()
        } else {
            theme.base().add_modifier(Modifier::BOLD)
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherTrack)),
                theme.muted(),
            ),
            Span::styled(track.clone(), style),
        ]));
    }
    if let Some(air) = &weather.air_temp {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherAir)),
                theme.muted(),
            ),
            Span::raw(air.clone()),
        ]));
    }
    if let Some(asphalt) = &weather.ground_temp {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherAsphalt)),
                theme.muted(),
            ),
            Span::raw(asphalt.clone()),
        ]));
    }
    if let Some(humidity) = &weather.humidity {
        lines.push(Line::from(vec![
            Span::styled(
                format!("  {}: ", locale.t(TextKey::WeatherHumidity)),
                theme.muted(),
            ),
            Span::raw(humidity.clone()),
        ]));
    }

    lines
}

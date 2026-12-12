//! Centered keyboard shortcuts help overlay (`?`).

use gpterm_core::{Locale, TextKey};
use ratatui::Frame;
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph, Wrap};

use crate::app::TuiApp;

/// Renders the centered help popup over the active view.
pub fn render(frame: &mut Frame<'_>, area: Rect, app: &mut TuiApp) {
    let popup = centered_rect(68, 76, area);
    app.hit_map.set_active_popup(popup);
    frame.render_widget(Clear, popup);

    let theme = app.theme;
    let lines = help_lines(app.locale, app);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(theme.accent_border())
        .style(theme.base())
        .title(Span::styled(
            format!(" {} ", app.locale.t(TextKey::HelpTitle)),
            theme.brand_title(),
        ));

    let paragraph = Paragraph::new(lines)
        .block(block)
        .style(theme.base())
        .wrap(Wrap { trim: false });

    frame.render_widget(paragraph, popup);
}

const HELP_ENTRIES_EN: &[(&str, &str)] = &[
    (
        "1 – 5",
        "Jump directly to Live, Standings, Calendar, Riders, or Teams",
    ),
    ("Tab / Shift+Tab", "Cycle next / previous top-level tab"),
    ("↑ / ↓ or k / j", "Move cursor up / down"),
    ("g / G (Home / End)", "Jump to first / last row"),
    (
        "PgUp / PgDn or K / J",
        "Scroll Details & Visuals panel up / down (also Shift+↑/↓)",
    ),
    (
        "← / → or h / l",
        "Switch Standings sub-tabs (Riders, BMW M Award, Teams, Constructors)",
    ),
    (
        "Enter",
        "Open selected Grand Prix weekend or Session classification",
    ),
    (
        "Esc",
        "Close popup or go up one level (Session → Event → Calendar)",
    ),
    (
        "Backspace / Alt+←",
        "Go back to previous view in navigation history (or up in Calendar)",
    ),
    ("[", "Switch to previous (older) season"),
    ("]", "Switch to next (newer) season"),
    (
        "c",
        "Cycle championship category (MotoGP, Moto2, Moto3, ...)",
    ),
    ("t", "Toggle official pre/post-season tests on Calendar"),
    ("r", "Force immediate refresh"),
    ("Space", "Pause / resume Live Timing auto-refresh"),
    (
        "z",
        "Zoom circuit map, rider portrait, or team photo fullscreen",
    ),
    (
        "o",
        "Open HD rider photo, team photo, or circuit map in OS viewer",
    ),
    (
        "D",
        "Toggle Developer Mode (live API & cache request console)",
    ),
    (
        "m",
        "Toggle mouse capture on/off (native terminal text selection)",
    ),
    ("Ctrl+L", "Force full screen redraw"),
    ("L", "Switch interface language (English / Français)"),
    ("?", "Toggle this help overlay"),
    ("q / Ctrl+C", "Quit GPterm"),
    (
        "Mouse (Click / 2×)",
        "Click tabs, rows, ↗ links in Details, visuals, footer; 2× opens GP/Session",
    ),
    (
        "Wheel / Drag / Right",
        "Wheel scrolls; click-drag copies text (OSC 52); right-click goes back",
    ),
];

const HELP_ENTRIES_FR: &[(&str, &str)] = &[
    (
        "1 – 5",
        "Aller directement vers Direct, Classements, Calendrier, Pilotes ou Équipes",
    ),
    ("Tab / Maj+Tab", "Onglet suivant / précédent"),
    ("↑ / ↓ ou k / j", "Monter / descendre dans la liste"),
    (
        "g / G (Début / Fin)",
        "Aller au début / à la fin de la liste",
    ),
    (
        "PgUp / PgDn ou K / J",
        "Faire défiler le panneau Détails & Visuels (aussi Maj+↑/↓)",
    ),
    (
        "← / → ou h / l",
        "Changer de sous-onglet Classements (Pilotes, BMW M Award, Équipes, Constructeurs)",
    ),
    (
        "Entrée",
        "Ouvrir le Grand Prix ou le classement de session sélectionné",
    ),
    (
        "Échap",
        "Fermer une popup ou remonter (Session → Événement → Calendrier)",
    ),
    (
        "Retour / Alt+←",
        "Revenir à la vue précédente dans l'historique (ou remonter dans Calendrier)",
    ),
    ("[", "Saison précédente (plus ancienne)"),
    ("]", "Saison suivante (plus récente)"),
    ("c", "Changer de catégorie (MotoGP, Moto2, Moto3, ...)"),
    (
        "t",
        "Afficher / masquer les essais officiels dans le Calendrier",
    ),
    ("r", "Actualiser immédiatement"),
    (
        "Espace",
        "Mettre en pause / reprendre l'auto-actualisation Live",
    ),
    (
        "z",
        "Agrandir le circuit, le portrait pilote ou la photo équipe",
    ),
    (
        "o",
        "Ouvrir la photo HD (pilote, équipe) ou le circuit dans la visionneuse",
    ),
    (
        "D",
        "Activer / masquer le Mode Développeur (requêtes API & cache)",
    ),
    (
        "m",
        "Activer / mettre en pause la capture souris (sélection native terminal)",
    ),
    ("Ctrl+L", "Forcer un rafraîchissement complet de l'écran"),
    ("L", "Changer la langue de l'interface (English / Français)"),
    ("?", "Afficher / masquer cette aide"),
    ("q / Ctrl+C", "Quitter GPterm"),
    (
        "Souris (Clic / 2×)",
        "Cliquer onglets, lignes, liens ↗ (Détails), visuels, pied ; 2× ouvre GP/Session",
    ),
    (
        "Molette / Glisser",
        "Molette défile ; clic-glisser copie le texte (OSC 52) ; clic droit = Retour",
    ),
];

fn help_lines(locale: Locale, app: &TuiApp) -> Vec<Line<'static>> {
    let entries = match locale {
        Locale::En => HELP_ENTRIES_EN,
        Locale::Fr => HELP_ENTRIES_FR,
    };

    let mut lines = Vec::with_capacity(entries.len() + 3);
    lines.push(Line::default());
    for (key, desc) in entries {
        lines.push(Line::from(vec![
            Span::styled(format!("  {key:<20}"), app.theme.table_header()),
            Span::raw(*desc),
        ]));
    }
    lines.push(Line::default());
    let close_hint = match locale {
        Locale::En => "  Press ?, Esc, or q to close.",
        Locale::Fr => "  Appuyez sur ?, Échap ou q pour fermer.",
    };
    lines.push(Line::from(Span::styled(close_hint, app.theme.muted())));
    lines
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}

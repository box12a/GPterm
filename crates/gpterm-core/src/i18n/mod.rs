//! Compile-time checked internationalization (`en` default, `fr` supported).

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Supported GPterm UI/CLI locales.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Locale {
    /// English (default).
    #[default]
    En,
    /// French.
    Fr,
}

impl Locale {
    /// Returns the BCP-47 lowercase language code (`"en"` or `"fr"`).
    pub const fn code(self) -> &'static str {
        match self {
            Self::En => "en",
            Self::Fr => "fr",
        }
    }

    /// Detects the preferred locale from standard `LC_ALL` / `LANG` environment variables,
    /// falling back to [`Locale::En`].
    pub fn detect_from_env() -> Self {
        let raw = std::env::var("LC_ALL")
            .ok()
            .filter(|v| !v.is_empty())
            .or_else(|| std::env::var("LANG").ok());

        match raw {
            Some(val) if val.to_ascii_lowercase().starts_with("fr") => Self::Fr,
            _ => Self::En,
        }
    }

    /// Translates a [`TextKey`] into a static localized string.
    pub const fn t(self, key: TextKey) -> &'static str {
        translate(self, key)
    }
}

impl fmt::Display for Locale {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.code())
    }
}

impl FromStr for Locale {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "en" | "en-us" | "en-gb" | "english" => Ok(Self::En),
            "fr" | "fr-fr" | "fr-ca" | "fr-be" | "fr-ch" | "french" | "francais" | "français" => {
                Ok(Self::Fr)
            }
            other => Err(format!(
                "unsupported locale '{other}' (expected 'en' or 'fr')"
            )),
        }
    }
}

/// Exhaustive catalog of translatable user-facing text keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextKey {
    /// Column: Position.
    ColPos,
    /// Column: Racing number.
    ColNum,
    /// Column: Rider name.
    ColRider,
    /// Column: Team name.
    ColTeam,
    /// Column: Constructor / Bike.
    ColConstructor,
    /// Column: Points.
    ColPoints,
    /// Column: Wins.
    ColWins,
    /// Column: Podiums.
    ColPodiums,
    /// Column: Sprint wins.
    ColSprintWins,
    /// Column: Time / Best lap.
    ColTime,
    /// Column: Gap to leader.
    ColGap,
    /// Column: Laps completed.
    ColLaps,
    /// Column: Top or average speed (generic).
    ColSpeed,
    /// Column: Average speed in km/h (races and sprints).
    ColAvgSpeed,
    /// Column: Top speed in km/h (practice and qualifying).
    ColTopSpeed,
    /// Column: Status.
    ColStatus,
    /// Column: Round / Code.
    ColRound,
    /// Column: Event / Grand Prix name.
    ColEvent,
    /// Column: Circuit name.
    ColCircuit,
    /// Column: Dates.
    ColDates,
    /// Column: Kind (GP / Test).
    ColKind,
    /// Column: Session code.
    ColSession,
    /// Column: Weather / Track.
    ColConditions,
    /// Column: Riders list.
    ColRiders,
    /// Column: Official hex color.
    ColColor,
    /// Column: Nationality.
    ColNation,
    /// Title: Riders World Championship Standings.
    TitleRidersStandings,
    /// Title: BMW M Award Qualifying Standings.
    TitleBmwAward,
    /// Title: Teams Championship Standings.
    TitleTeamsStandings,
    /// Title: Constructors Championship Standings.
    TitleConstructorsStandings,
    /// Title: Season Calendar.
    TitleCalendar,
    /// Title: Event Overview.
    TitleEventDetail,
    /// Title: Starting Grid.
    TitleStartingGrid,
    /// Title: Session Classification.
    TitleSessionClassification,
    /// Title: Live Timing.
    TitleLiveTiming,
    /// Title: Riders Roster.
    TitleRiders,
    /// Title: Teams Roster.
    TitleTeams,
    /// Title: Disk Cache Info.
    TitleCacheInfo,
    /// Weekend format label: Legacy single qualifying (pre-2013).
    FormatLegacyQualifying,
    /// Weekend format label: Classic Q1/Q2 without Sprint (2013–2022 & Moto2/Moto3).
    FormatClassicQ1Q2,
    /// Weekend format label: Sprint Era v1 (2023–2026 unified Sprint+GP grid).
    FormatSprintUnified2023,
    /// Weekend format label: Sprint Era v2 (2027+ split Sprint Qualifying & GP Q1/Q2, no WarmUp).
    FormatSprintSplit2027,
    /// Weekend format label: Multi-race format (e.g., MotoE).
    FormatMultiRace,
    /// Weekend format label: Official Test.
    FormatTest,
    /// Weekend format label: Dynamic / custom API-driven format.
    FormatDynamic,
    /// Notice displayed when standings are aggregated in `gpterm-core`.
    NoteDerivedStandings,
    /// Notice displayed when TUI is not yet wired in Stage 3 and CLI fallback renders instead.
    NoteTuiFallbackStage3,
    /// Label for empty results.
    MsgNoData,
    /// Label for live session active badge.
    BadgeLive,
    /// Label for finished session badge.
    BadgeFinished,
    /// Label for pit lane badge.
    BadgePit,
    /// Label for Grand Prix kind.
    KindGrandPrix,
    /// Label for Test kind.
    KindTest,
    /// Cache cleared summary label.
    MsgCacheCleared,
    /// TUI tab: Live Timing.
    TabLive,
    /// TUI tab: Standings.
    TabStandings,
    /// TUI tab: Calendar.
    TabCalendar,
    /// TUI tab: Riders.
    TabRiders,
    /// TUI tab: Teams.
    TabTeams,
    /// TUI sub-tab: Riders standings.
    SubTabRiders,
    /// TUI sub-tab: BMW M Award.
    SubTabBmwAward,
    /// TUI sub-tab: Teams standings.
    SubTabTeams,
    /// TUI sub-tab: Constructors standings.
    SubTabConstructors,
    /// TUI weather block title.
    WeatherTitle,
    /// TUI weather label: sky condition.
    WeatherSky,
    /// TUI weather label: track surface.
    WeatherTrack,
    /// TUI weather label: ambient air temperature.
    WeatherAir,
    /// TUI weather label: track asphalt temperature.
    WeatherAsphalt,
    /// TUI weather label: relative humidity.
    WeatherHumidity,
    /// TUI detail panel title.
    PanelDetails,
    /// TUI status: loading data.
    StatusLoading,
    /// TUI status: auto-refresh active.
    StatusAutoRefreshOn,
    /// TUI status: auto-refresh paused.
    StatusAutoRefreshOff,
    /// TUI help overlay title.
    HelpTitle,
    /// TUI footer keybinding hint.
    HelpFooterBar,
    /// TUI label when visual images are disabled or unavailable.
    MsgImagesDisabled,
    /// TUI calendar tests toggle indicator.
    LabelTestsIncluded,
    /// TUI calendar empty-state hint when a season has no published Grands Prix yet.
    MsgNoGrandPrixForSeason,
    /// TUI empty-state message when no standings are published yet for a season/category.
    MsgNoStandingsForSeason,
    /// TUI live timing standby status when no session is currently active.
    StatusStandby,
    /// TUI label for next scheduled track session.
    LabelNext,
    /// TUI label when the next scheduled session belongs to a new upcoming event.
    LabelNextEvent,
    /// TUI message when upstream MotoGP API blocks a standings query (HTTP 424).
    MsgStandingsApiBlocked,
    /// Label for event categories (especially official tests).
    LabelCategories,
    /// Title for the zoomed circuit map popup (`z`).
    CircuitZoomTitle,
    /// Title for the zoomed photo popup (`z`) on Riders / Teams tabs.
    PhotoZoomTitle,
    /// Compact hint below zoomable photos (`(z) Zoom`).
    HintZoom,
    /// Compact circuit legend: Start/Finish & Sectors.
    LegendFinishSectors,
    /// Compact circuit legend: Speed Trap.
    LegendSpeedTrap,
    /// Full circuit legend: Start/Finish & Sector splits.
    LegendFullFinish,
    /// Full circuit legend: Speed Trap.
    LegendFullSpeed,
    /// Full circuit legend: Corner numbers & Pit lane.
    LegendFullTurns,
    /// Circuit spec label: Track length.
    SpecLength,
    /// Circuit spec label: Corners count.
    SpecCorners,
    /// Circuit spec label: Longest straight.
    SpecStraight,
    /// Circuit spec label: Track width.
    SpecWidth,
    /// Short directional indicator for left corners (`L` / `G`).
    SpecLeftShort,
    /// Short directional indicator for right corners (`R` / `D`).
    SpecRightShort,
    /// Live details label: Auto-refresh.
    AutoRefreshLabel,
    /// Live details prefix when actively polling (e.g., `"every"` / `"toutes les"`).
    AutoRefreshEveryPrefix,
    /// Live details prefix when in standby waiting for next session (e.g., `"resumes"` / `"reprise"`).
    AutoRefreshResumesPrefix,
    /// Live details suffix explaining wake-up window (e.g., `"2m before session"` / `"2m avant session"`).
    AutoRefreshBeforeSession,
    /// Live details status when no upcoming session is scheduled.
    AutoRefreshManualHint,
    /// Live status badge: Red Flag.
    BadgeRedFlag,
    /// Live status badge: Interrupted.
    BadgeInterrupted,
    /// Live status badge: Delayed.
    BadgeDelayed,
    /// Live table title when the displayed session has ended.
    TitleLastSessionFinished,
    /// Live table title under a Red Flag.
    TitleLiveRedFlag,
    /// Live table title when a session is interrupted.
    TitleLiveInterrupted,
    /// Live table title when a session is delayed.
    TitleLiveDelayed,
    /// Label for the user's local timezone clock (`Your time` / `Votre heure`).
    LabelClientTime,
    /// Label for the circuit's local timezone clock (`Track time` / `Heure circuit`).
    LabelTrackTime,
    /// Short suffix for compact circuit-time banner display (`track` / `circuit`).
    SuffixTrackShort,
    /// Section heading for session schedule timestamps in Calendar Event details (`Schedule` / `Horaire`).
    LabelSessionSchedule,
    /// Live banner label when the next scheduled slot is a session in the current event (`Next Session` / `Prochaine session`).
    LabelNextSession,
    /// Non-classified section header for DNF riders (`DNF — Did Not Finish` / `DNF — Abandon`).
    GroupDnfHeader,
    /// Non-classified section header for NC riders (`NC — Not Classified` / `NC — Non classé`).
    GroupNcHeader,
    /// Non-classified section header for DNS riders (`DNS — Did Not Start` / `DNS — Non partant`).
    GroupDnsHeader,
    /// Non-classified section header for DSQ riders (`DSQ — Disqualified` / `DSQ — Disqualifié`).
    GroupDsqHeader,
    /// Developer Mode request console title.
    TitleDevConsole,
    /// Developer Mode empty state when no requests have been recorded yet.
    MsgNoRequestsYet,
    /// Compact hint to open the high-resolution official visual in the OS viewer (`(o) Open HD`).
    HintOpenHdVisual,
    /// Action hint displayed inside clean text-terminal rider/team cards (`[o] Open HD photo`).
    HintOpenHdPhoto,
    /// Short informational note when inline HD photos require a graphics-capable terminal.
    NoteGraphicsTerminalPhotos,
    /// Section heading for previous championship seasons on Riders / Teams details.
    SectionPrevChampionships,
    /// Empty-state note when a rookie rider has no prior GP championship standings.
    MsgRookieNoHistory,
    /// Empty-state note when no recent historical standings were found for a team.
    MsgTeamNoHistory,
    /// Compact contextual footer button when cross-view navigation history is non-empty.
    FooterNavBack,
    /// Temporary info notice when only a single category exists for the selected season.
    InfoOnlyOneCategory,
    /// Temporary info notice when the user attempts a locked season/category shortcut on Live.
    InfoLiveLocked,
    /// Temporary info notice when the user presses `c` on the Calendar season list.
    InfoCalendarCategoryLocked,
    /// Temporary info notice prefix when a linked rider is absent from the target season roster.
    InfoRiderNotInSeason,
    /// Temporary info notice prefix when a linked team is absent from the target season roster.
    InfoTeamNotInSeason,
    /// Live details label: session metadata (`Session` / `Séance`).
    LabelSession,
    /// Live details label: scheduled GP/Sprint race distance (`Distance` / `Distance`).
    LabelRaceDistance,
    /// Plural unit label for laps (`laps` / `tours`).
    UnitLaps,
    /// Short singular label for lap number (`Lap` / `Tour`).
    UnitLapShort,
    /// Live rider details label: bike/constructor (`Bike` / `Moto`).
    LabelBike,
    /// Live rider details label: best lap time (`Best` / `Meilleur`).
    LabelBestLap,
    /// Live rider details label: last lap time (`Last` / `Dernier`).
    LabelLastLap,
    /// Live rider details label: gap to leader / previous rider (`Gap` / `Écart`).
    LabelGap,
    /// Compact suffix denoting gap to the session leader (`leader` / `leader`).
    SuffixLeader,
    /// Compact suffix denoting gap to the rider immediately ahead (`prev` / `préc.`).
    SuffixPrev,
    /// Live rider details label: current track/pit status (`Track` / `Piste`).
    LabelTrackStatus,
    /// Live rider track status when in pit lane / box (`In Pit (Box)` / `Aux stands`).
    StatusInPit,
    /// Live rider track status when out on track (`On Track` / `En piste`).
    StatusOnTrack,
    /// Contextual Live footer toggle label when auto-refresh is enabled (`Space Auto` / `Espace Auto`).
    FooterAutoRefreshOn,
    /// Contextual Live footer toggle label when switched to manual refresh (`Space Manual` / `Espace Manuel`).
    FooterAutoRefreshOff,
}

/// Translates a [`TextKey`] for the given [`Locale`].
#[allow(clippy::too_many_lines, clippy::match_same_arms)]
pub const fn translate(locale: Locale, key: TextKey) -> &'static str {
    match (locale, key) {
        (Locale::En, TextKey::ColPos) => "POS",
        (Locale::Fr, TextKey::ColPos) => "POS",
        (Locale::En, TextKey::ColNum) => "#",
        (Locale::Fr, TextKey::ColNum) => "#",
        (Locale::En, TextKey::ColRider) => "RIDER",
        (Locale::Fr, TextKey::ColRider) => "PILOTE",
        (Locale::En, TextKey::ColTeam) => "TEAM",
        (Locale::Fr, TextKey::ColTeam) => "ÉQUIPE",
        (Locale::En, TextKey::ColConstructor) => "BIKE",
        (Locale::Fr, TextKey::ColConstructor) => "MOTO",
        (Locale::En, TextKey::ColPoints) => "PTS",
        (Locale::Fr, TextKey::ColPoints) => "PTS",
        (Locale::En, TextKey::ColWins) => "WINS",
        (Locale::Fr, TextKey::ColWins) => "VICT.",
        (Locale::En, TextKey::ColPodiums) => "POD",
        (Locale::Fr, TextKey::ColPodiums) => "POD",
        (Locale::En, TextKey::ColSprintWins) => "SPR W",
        (Locale::Fr, TextKey::ColSprintWins) => "SPR V",
        (Locale::En, TextKey::ColTime) => "TIME",
        (Locale::Fr, TextKey::ColTime) => "TEMPS",
        (Locale::En, TextKey::ColGap) => "GAP",
        (Locale::Fr, TextKey::ColGap) => "ÉCART",
        (Locale::En, TextKey::ColLaps) => "LAPS",
        (Locale::Fr, TextKey::ColLaps) => "TOURS",
        (Locale::En, TextKey::ColSpeed) => "KM/H",
        (Locale::Fr, TextKey::ColSpeed) => "KM/H",
        (Locale::En, TextKey::ColAvgSpeed) => "AVG KM/H",
        (Locale::Fr, TextKey::ColAvgSpeed) => "MOY KM/H",
        (Locale::En, TextKey::ColTopSpeed) => "TOP KM/H",
        (Locale::Fr, TextKey::ColTopSpeed) => "MAX KM/H",
        (Locale::En, TextKey::ColStatus) => "STATUS",
        (Locale::Fr, TextKey::ColStatus) => "STATUT",
        (Locale::En, TextKey::ColRound) => "CODE",
        (Locale::Fr, TextKey::ColRound) => "CODE",
        (Locale::En, TextKey::ColEvent) => "EVENT",
        (Locale::Fr, TextKey::ColEvent) => "ÉVÉNEMENT",
        (Locale::En, TextKey::ColCircuit) => "CIRCUIT",
        (Locale::Fr, TextKey::ColCircuit) => "CIRCUIT",
        (Locale::En, TextKey::ColDates) => "DATES",
        (Locale::Fr, TextKey::ColDates) => "DATES",
        (Locale::En, TextKey::ColKind) => "TYPE",
        (Locale::Fr, TextKey::ColKind) => "TYPE",
        (Locale::En, TextKey::ColSession) => "SESSION",
        (Locale::Fr, TextKey::ColSession) => "SESSION",
        (Locale::En, TextKey::ColConditions) => "TRACK / WEATHER",
        (Locale::Fr, TextKey::ColConditions) => "PISTE / MÉTÉO",
        (Locale::En, TextKey::ColRiders) => "RIDERS",
        (Locale::Fr, TextKey::ColRiders) => "PILOTES",
        (Locale::En, TextKey::ColColor) => "COLOR",
        (Locale::Fr, TextKey::ColColor) => "COULEUR",
        (Locale::En, TextKey::ColNation) => "NAT",
        (Locale::Fr, TextKey::ColNation) => "NAT",
        (Locale::En, TextKey::TitleRidersStandings) => "World Championship — Riders Standings",
        (Locale::Fr, TextKey::TitleRidersStandings) => "Championnat du Monde — Classement Pilotes",
        (Locale::En, TextKey::TitleBmwAward) => "BMW M Award — Qualifying Standings",
        (Locale::Fr, TextKey::TitleBmwAward) => "BMW M Award — Classement Qualifications",
        (Locale::En, TextKey::TitleTeamsStandings) => "World Championship — Teams Standings",
        (Locale::Fr, TextKey::TitleTeamsStandings) => "Championnat du Monde — Classement Équipes",
        (Locale::En, TextKey::TitleConstructorsStandings) => {
            "World Championship — Constructors Standings"
        }
        (Locale::Fr, TextKey::TitleConstructorsStandings) => {
            "Championnat du Monde — Classement Constructeurs"
        }
        (Locale::En, TextKey::TitleCalendar) => "Season Calendar",
        (Locale::Fr, TextKey::TitleCalendar) => "Calendrier de la Saison",
        (Locale::En, TextKey::TitleEventDetail) => "Grand Prix Weekend",
        (Locale::Fr, TextKey::TitleEventDetail) => "Week-end de Grand Prix",
        (Locale::En, TextKey::TitleStartingGrid) => "Starting Grid",
        (Locale::Fr, TextKey::TitleStartingGrid) => "Grille de Départ",
        (Locale::En, TextKey::TitleSessionClassification) => "Session Classification",
        (Locale::Fr, TextKey::TitleSessionClassification) => "Classement de Session",
        (Locale::En, TextKey::TitleLiveTiming) => "Live Timing",
        (Locale::Fr, TextKey::TitleLiveTiming) => "Chronométrage en Direct",
        (Locale::En, TextKey::TitleRiders) => "Official Riders Roster",
        (Locale::Fr, TextKey::TitleRiders) => "Liste Officielle des Pilotes",
        (Locale::En, TextKey::TitleTeams) => "Official Teams Roster",
        (Locale::Fr, TextKey::TitleTeams) => "Liste Officielle des Équipes",
        (Locale::En, TextKey::TitleCacheInfo) => "Disk Cache Summary",
        (Locale::Fr, TextKey::TitleCacheInfo) => "État du Cache Disque",
        (Locale::En, TextKey::FormatLegacyQualifying) => "Legacy Format (Single Qualifying)",
        (Locale::Fr, TextKey::FormatLegacyQualifying) => "Format Historique (Qualification Unique)",
        (Locale::En, TextKey::FormatClassicQ1Q2) => "Classic Q1/Q2 Format (No Sprint)",
        (Locale::Fr, TextKey::FormatClassicQ1Q2) => "Format Classique Q1/Q2 (Sans Sprint)",
        (Locale::En, TextKey::FormatSprintUnified2023) => {
            "2023–2026 Sprint Format (Unified Sprint + GP Grid)"
        }
        (Locale::Fr, TextKey::FormatSprintUnified2023) => {
            "Format Sprint 2023–2026 (Grille Unifiée Sprint + GP)"
        }
        (Locale::En, TextKey::FormatSprintSplit2027) => {
            "2027+ Format (Split Sprint Qualifying & GP Q1/Q2, No MotoGP WarmUp)"
        }
        (Locale::Fr, TextKey::FormatSprintSplit2027) => {
            "Format 2027+ (Qualif Sprint & Qualif GP Séparées, Sans WarmUp MotoGP)"
        }
        (Locale::En, TextKey::FormatMultiRace) => "Multi-Race Weekend Format",
        (Locale::Fr, TextKey::FormatMultiRace) => "Format Week-end Multi-Courses",
        (Locale::En, TextKey::FormatTest) => "Official Test Format",
        (Locale::Fr, TextKey::FormatTest) => "Format Essais Officiels",
        (Locale::En, TextKey::FormatDynamic) => "Dynamic API Weekend Format",
        (Locale::Fr, TextKey::FormatDynamic) => "Format Week-end Dynamique API",
        (Locale::En, TextKey::NoteDerivedStandings) => "Calculated from rider standings",
        (Locale::Fr, TextKey::NoteDerivedStandings) => "Calculé à partir des points pilotes",
        (Locale::En, TextKey::NoteTuiFallbackStage3) => {
            "[GPterm] Interactive TUI launches in Milestone 3; rendering CLI table output (pass --cli or --json to silence this note)."
        }
        (Locale::Fr, TextKey::NoteTuiFallbackStage3) => {
            "[GPterm] La TUI interactive arrive au Jalon 3 ; affichage direct en tableau CLI (ajoutez --cli ou --json pour masquer cette note)."
        }
        (Locale::En, TextKey::MsgNoData) => "No data available.",
        (Locale::Fr, TextKey::MsgNoData) => "Aucune donnée disponible.",
        (Locale::En, TextKey::BadgeLive) => "LIVE",
        (Locale::Fr, TextKey::BadgeLive) => "EN DIRECT",
        (Locale::En, TextKey::BadgeFinished) => "FINISHED",
        (Locale::Fr, TextKey::BadgeFinished) => "TERMINÉ",
        (Locale::En, TextKey::BadgePit) => "PIT",
        (Locale::Fr, TextKey::BadgePit) => "STAND",
        (Locale::En, TextKey::KindGrandPrix) => "GP",
        (Locale::Fr, TextKey::KindGrandPrix) => "GP",
        (Locale::En, TextKey::KindTest) => "TEST",
        (Locale::Fr, TextKey::KindTest) => "TEST",
        (Locale::En, TextKey::MsgCacheCleared) => "Cache cleared.",
        (Locale::Fr, TextKey::MsgCacheCleared) => "Cache vidé.",
        (Locale::En, TextKey::TabLive) => "Live",
        (Locale::Fr, TextKey::TabLive) => "Direct",
        (Locale::En, TextKey::TabStandings) => "Standings",
        (Locale::Fr, TextKey::TabStandings) => "Classements",
        (Locale::En, TextKey::TabCalendar) => "Calendar",
        (Locale::Fr, TextKey::TabCalendar) => "Calendrier",
        (Locale::En, TextKey::TabRiders) => "Riders",
        (Locale::Fr, TextKey::TabRiders) => "Pilotes",
        (Locale::En, TextKey::TabTeams) => "Teams",
        (Locale::Fr, TextKey::TabTeams) => "Équipes",
        (Locale::En, TextKey::SubTabRiders) => "Riders",
        (Locale::Fr, TextKey::SubTabRiders) => "Pilotes",
        (Locale::En, TextKey::SubTabBmwAward) => "BMW M Award",
        (Locale::Fr, TextKey::SubTabBmwAward) => "BMW M Award",
        (Locale::En, TextKey::SubTabTeams) => "Teams",
        (Locale::Fr, TextKey::SubTabTeams) => "Équipes",
        (Locale::En, TextKey::SubTabConstructors) => "Constructors",
        (Locale::Fr, TextKey::SubTabConstructors) => "Constructeurs",
        (Locale::En, TextKey::WeatherTitle) => "Track Weather",
        (Locale::Fr, TextKey::WeatherTitle) => "Météo Piste",
        (Locale::En, TextKey::WeatherSky) => "Sky",
        (Locale::Fr, TextKey::WeatherSky) => "Ciel",
        (Locale::En, TextKey::WeatherTrack) => "Track",
        (Locale::Fr, TextKey::WeatherTrack) => "Piste",
        (Locale::En, TextKey::WeatherAir) => "Air",
        (Locale::Fr, TextKey::WeatherAir) => "Air",
        (Locale::En, TextKey::WeatherAsphalt) => "Asphalt",
        (Locale::Fr, TextKey::WeatherAsphalt) => "Asphalte",
        (Locale::En, TextKey::WeatherHumidity) => "Humidity",
        (Locale::Fr, TextKey::WeatherHumidity) => "Humidité",
        (Locale::En, TextKey::PanelDetails) => "Details & Visuals",
        (Locale::Fr, TextKey::PanelDetails) => "Détails & Visuels",
        (Locale::En, TextKey::StatusLoading) => "Loading...",
        (Locale::Fr, TextKey::StatusLoading) => "Chargement...",
        (Locale::En, TextKey::StatusAutoRefreshOn) => "Auto-refresh: ON",
        (Locale::Fr, TextKey::StatusAutoRefreshOn) => "Auto-actu : ON",
        (Locale::En, TextKey::StatusAutoRefreshOff) => "Auto-refresh: PAUSED",
        (Locale::Fr, TextKey::StatusAutoRefreshOff) => "Auto-actu : PAUSE",
        (Locale::En, TextKey::HelpTitle) => "GPterm — Keyboard Shortcuts",
        (Locale::Fr, TextKey::HelpTitle) => "GPterm — Raccourcis Clavier",
        (Locale::En, TextKey::HelpFooterBar) => {
            "1-5/Tab Tabs  ↑↓/jk Nav  ←→/hl Sub  Enter Open  Esc Back  [/] Season  c Cat  r Refresh  L Lang  ? Help  q Quit"
        }
        (Locale::Fr, TextKey::HelpFooterBar) => {
            "1-5/Tab Onglets  ↑↓/jk Nav  ←→/hl Sous  Enter Ouvrir  Esc Retour  [/] Saison  c Cat  r Actu  L Lang  ? Aide  q Quitter"
        }
        (Locale::En, TextKey::MsgImagesDisabled) => "Images disabled (--no-images)",
        (Locale::Fr, TextKey::MsgImagesDisabled) => "Images désactivées (--no-images)",
        (Locale::En, TextKey::LabelTestsIncluded) => "Tests: ON (t)",
        (Locale::Fr, TextKey::LabelTestsIncluded) => "Tests : OUI (t)",
        (Locale::En, TextKey::MsgNoGrandPrixForSeason) => {
            "No Grands Prix published for this season yet — press 't' to include official tests or '[' for the previous season."
        }
        (Locale::Fr, TextKey::MsgNoGrandPrixForSeason) => {
            "Aucun Grand Prix publié pour cette saison — appuyez sur 't' pour afficher les essais officiels ou '[' pour la saison précédente."
        }
        (Locale::En, TextKey::MsgNoStandingsForSeason) => {
            "No standings published for this season and category yet."
        }
        (Locale::Fr, TextKey::MsgNoStandingsForSeason) => {
            "Aucun classement publié pour cette saison et catégorie."
        }
        (Locale::En, TextKey::StatusStandby) => "Standby",
        (Locale::Fr, TextKey::StatusStandby) => "Veille",
        (Locale::En, TextKey::LabelNext) => "Next",
        (Locale::Fr, TextKey::LabelNext) => "Suivant",
        (Locale::En, TextKey::LabelNextEvent) => "Next Event",
        (Locale::Fr, TextKey::LabelNextEvent) => "Prochain événement",
        (Locale::En, TextKey::MsgStandingsApiBlocked) => {
            "Standings temporarily blocked by the MotoGP API (HTTP 424)."
        }
        (Locale::Fr, TextKey::MsgStandingsApiBlocked) => {
            "Classement temporairement bloqué par l'API MotoGP (HTTP 424)."
        }
        (Locale::En, TextKey::LabelCategories) => "Categories",
        (Locale::Fr, TextKey::LabelCategories) => "Catégories",
        (Locale::En, TextKey::CircuitZoomTitle) => "Circuit Map (z / Esc to close)",
        (Locale::Fr, TextKey::CircuitZoomTitle) => "Plan du Circuit (z / Échap pour fermer)",
        (Locale::En, TextKey::PhotoZoomTitle) => "Fullscreen View (z / Esc to close)",
        (Locale::Fr, TextKey::PhotoZoomTitle) => "Vue Agrandie (z / Échap pour fermer)",
        (Locale::En, TextKey::HintZoom) => "(z) Zoom",
        (Locale::Fr, TextKey::HintZoom) => "(z) Agrandir",
        (Locale::En, TextKey::LegendFinishSectors) => "FL/I1-I3",
        (Locale::Fr, TextKey::LegendFinishSectors) => "FL/I1-I3",
        (Locale::En, TextKey::LegendSpeedTrap) => "Speed Trap",
        (Locale::Fr, TextKey::LegendSpeedTrap) => "Speed Trap",
        (Locale::En, TextKey::LegendFullFinish) => "Start/Finish (FL) & Sector splits (I1–I3)",
        (Locale::Fr, TextKey::LegendFullFinish) => "Départ/Arrivée (FL) & Secteurs (I1–I3)",
        (Locale::En, TextKey::LegendFullSpeed) => "Speed Trap (S)",
        (Locale::Fr, TextKey::LegendFullSpeed) => "Radar de vitesse max (S)",
        (Locale::En, TextKey::LegendFullTurns) => "Corner numbers & Pit lane",
        (Locale::Fr, TextKey::LegendFullTurns) => "Numéros de virages & Voie des stands",
        (Locale::En, TextKey::SpecLength) => "Length",
        (Locale::Fr, TextKey::SpecLength) => "Longueur",
        (Locale::En, TextKey::SpecCorners) => "Corners",
        (Locale::Fr, TextKey::SpecCorners) => "Virages",
        (Locale::En, TextKey::SpecStraight) => "Straight",
        (Locale::Fr, TextKey::SpecStraight) => "Ligne droite",
        (Locale::En, TextKey::SpecWidth) => "Width",
        (Locale::Fr, TextKey::SpecWidth) => "Largeur",
        (Locale::En, TextKey::SpecLeftShort) => "L",
        (Locale::Fr, TextKey::SpecLeftShort) => "G",
        (Locale::En, TextKey::SpecRightShort) => "R",
        (Locale::Fr, TextKey::SpecRightShort) => "D",
        (Locale::En, TextKey::AutoRefreshLabel) => "Auto-refresh",
        (Locale::Fr, TextKey::AutoRefreshLabel) => "Auto-actu",
        (Locale::En, TextKey::AutoRefreshEveryPrefix) => "every",
        (Locale::Fr, TextKey::AutoRefreshEveryPrefix) => "toutes les",
        (Locale::En, TextKey::AutoRefreshResumesPrefix) => "resumes",
        (Locale::Fr, TextKey::AutoRefreshResumesPrefix) => "reprise",
        (Locale::En, TextKey::AutoRefreshBeforeSession) => "2m before session",
        (Locale::Fr, TextKey::AutoRefreshBeforeSession) => "2m avant session",
        (Locale::En, TextKey::AutoRefreshManualHint) => "manual only (r)",
        (Locale::Fr, TextKey::AutoRefreshManualHint) => "manuel uniquement (r)",
        (Locale::En, TextKey::BadgeRedFlag) => "RED FLAG",
        (Locale::Fr, TextKey::BadgeRedFlag) => "DRAPEAU ROUGE",
        (Locale::En, TextKey::BadgeInterrupted) => "INTERRUPTED",
        (Locale::Fr, TextKey::BadgeInterrupted) => "INTERROMPUE",
        (Locale::En, TextKey::BadgeDelayed) => "DELAYED",
        (Locale::Fr, TextKey::BadgeDelayed) => "RETARDÉE",
        (Locale::En, TextKey::TitleLastSessionFinished) => "Last Session — Finished",
        (Locale::Fr, TextKey::TitleLastSessionFinished) => "Dernière Session — Terminée",
        (Locale::En, TextKey::TitleLiveRedFlag) => "Live Timing — Red Flag",
        (Locale::Fr, TextKey::TitleLiveRedFlag) => "Chronométrage — Drapeau Rouge",
        (Locale::En, TextKey::TitleLiveInterrupted) => "Live Timing — Interrupted",
        (Locale::Fr, TextKey::TitleLiveInterrupted) => "Chronométrage — Interrompue",
        (Locale::En, TextKey::TitleLiveDelayed) => "Live Timing — Delayed",
        (Locale::Fr, TextKey::TitleLiveDelayed) => "Chronométrage — Retardée",
        (Locale::En, TextKey::LabelClientTime) => "Your time",
        (Locale::Fr, TextKey::LabelClientTime) => "Votre heure",
        (Locale::En, TextKey::LabelTrackTime) => "Track time",
        (Locale::Fr, TextKey::LabelTrackTime) => "Heure circuit",
        (Locale::En, TextKey::SuffixTrackShort) => "track",
        (Locale::Fr, TextKey::SuffixTrackShort) => "circuit",
        (Locale::En, TextKey::LabelSessionSchedule) => "Schedule",
        (Locale::Fr, TextKey::LabelSessionSchedule) => "Horaire",
        (Locale::En, TextKey::LabelNextSession) => "Next Session",
        (Locale::Fr, TextKey::LabelNextSession) => "Prochaine session",
        (Locale::En, TextKey::GroupDnfHeader) => "DNF — Did Not Finish",
        (Locale::Fr, TextKey::GroupDnfHeader) => "DNF — Abandon",
        (Locale::En, TextKey::GroupNcHeader) => "NC — Not Classified",
        (Locale::Fr, TextKey::GroupNcHeader) => "NC — Non classé",
        (Locale::En, TextKey::GroupDnsHeader) => "DNS — Did Not Start",
        (Locale::Fr, TextKey::GroupDnsHeader) => "DNS — Non partant",
        (Locale::En, TextKey::GroupDsqHeader) => "DSQ — Disqualified",
        (Locale::Fr, TextKey::GroupDsqHeader) => "DSQ — Disqualifié",
        (Locale::En, TextKey::TitleDevConsole) => {
            "Developer Mode — API & Cache Requests (D to close)"
        }
        (Locale::Fr, TextKey::TitleDevConsole) => {
            "Mode Développeur — Requêtes API & Cache (D pour fermer)"
        }
        (Locale::En, TextKey::MsgNoRequestsYet) => "No requests recorded yet.",
        (Locale::Fr, TextKey::MsgNoRequestsYet) => "Aucune requête enregistrée pour le moment.",
        (Locale::En, TextKey::HintOpenHdVisual) => "(o) Open HD",
        (Locale::Fr, TextKey::HintOpenHdVisual) => "(o) Ouvrir HD",
        (Locale::En, TextKey::HintOpenHdPhoto) => "Press 'o' to open HD photo in system viewer",
        (Locale::Fr, TextKey::HintOpenHdPhoto) => {
            "Appuyez sur 'o' pour ouvrir la photo HD dans la visionneuse"
        }
        (Locale::En, TextKey::NoteGraphicsTerminalPhotos) => {
            "Inline HD photos auto-enable in Rio, Kitty, Ghostty, WezTerm, or Foot."
        }
        (Locale::Fr, TextKey::NoteGraphicsTerminalPhotos) => {
            "Photos HD intégrées automatiques sur Rio, Kitty, Ghostty, WezTerm ou Foot."
        }
        (Locale::En, TextKey::SectionPrevChampionships) => "Previous Championships",
        (Locale::Fr, TextKey::SectionPrevChampionships) => "Championnats précédents",
        (Locale::En, TextKey::MsgRookieNoHistory) => "Rookie — no previous GP standings",
        (Locale::Fr, TextKey::MsgRookieNoHistory) => "Rookie — aucun classement GP précédent",
        (Locale::En, TextKey::MsgTeamNoHistory) => "No previous team standings found",
        (Locale::Fr, TextKey::MsgTeamNoHistory) => "Aucun classement équipe précédent trouvé",
        (Locale::En, TextKey::FooterNavBack) => "⌫ Back",
        (Locale::Fr, TextKey::FooterNavBack) => "⌫ Retour",
        (Locale::En, TextKey::InfoOnlyOneCategory) => {
            "Only one category is available for this season"
        }
        (Locale::Fr, TextKey::InfoOnlyOneCategory) => {
            "Une seule catégorie est disponible pour cette saison"
        }
        (Locale::En, TextKey::InfoLiveLocked) => {
            "Live view is locked to the active session (switch tab to browse seasons)"
        }
        (Locale::Fr, TextKey::InfoLiveLocked) => {
            "La vue Direct est figée sur la session en cours (changez d'onglet pour naviguer)"
        }
        (Locale::En, TextKey::InfoCalendarCategoryLocked) => {
            "Open a Grand Prix event (Enter) before switching category"
        }
        (Locale::Fr, TextKey::InfoCalendarCategoryLocked) => {
            "Ouvrez un Grand Prix (Entrée) avant de changer de catégorie"
        }
        (Locale::En, TextKey::InfoRiderNotInSeason) => "Rider not on the grid for",
        (Locale::Fr, TextKey::InfoRiderNotInSeason) => "Pilote absent de la grille",
        (Locale::En, TextKey::InfoTeamNotInSeason) => "Team not found on the grid for",
        (Locale::Fr, TextKey::InfoTeamNotInSeason) => "Équipe absente de la grille",
        (Locale::En, TextKey::LabelSession) => "Session",
        (Locale::Fr, TextKey::LabelSession) => "Séance",
        (Locale::En, TextKey::LabelRaceDistance) => "Distance",
        (Locale::Fr, TextKey::LabelRaceDistance) => "Distance",
        (Locale::En, TextKey::UnitLaps) => "laps",
        (Locale::Fr, TextKey::UnitLaps) => "tours",
        (Locale::En, TextKey::UnitLapShort) => "Lap",
        (Locale::Fr, TextKey::UnitLapShort) => "Tour",
        (Locale::En, TextKey::LabelBike) => "Bike",
        (Locale::Fr, TextKey::LabelBike) => "Moto",
        (Locale::En, TextKey::LabelBestLap) => "Best",
        (Locale::Fr, TextKey::LabelBestLap) => "Meilleur",
        (Locale::En, TextKey::LabelLastLap) => "Last",
        (Locale::Fr, TextKey::LabelLastLap) => "Dernier",
        (Locale::En, TextKey::LabelGap) => "Gap",
        (Locale::Fr, TextKey::LabelGap) => "Écart",
        (Locale::En, TextKey::SuffixLeader) => "leader",
        (Locale::Fr, TextKey::SuffixLeader) => "leader",
        (Locale::En, TextKey::SuffixPrev) => "prev",
        (Locale::Fr, TextKey::SuffixPrev) => "préc.",
        (Locale::En, TextKey::LabelTrackStatus) => "Track",
        (Locale::Fr, TextKey::LabelTrackStatus) => "Piste",
        (Locale::En, TextKey::StatusInPit) => "In Pit (Box)",
        (Locale::Fr, TextKey::StatusInPit) => "Aux stands",
        (Locale::En, TextKey::StatusOnTrack) => "On Track",
        (Locale::Fr, TextKey::StatusOnTrack) => "En piste",
        (Locale::En, TextKey::FooterAutoRefreshOn) => "Space Auto",
        (Locale::Fr, TextKey::FooterAutoRefreshOn) => "Espace Auto",
        (Locale::En, TextKey::FooterAutoRefreshOff) => "Space Manual",
        (Locale::Fr, TextKey::FooterAutoRefreshOff) => "Espace Manuel",
    }
}

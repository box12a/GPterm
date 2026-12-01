//! Multi-era Grand Prix weekend format detection (ADR-0002).
//!
//! Supports historical pre-2013 and 2013–2022 formats, the 2023–2026 unified-grid Sprint era,
//! the 2027+ split Sprint Qualifying / GP Qualifying / no-WarmUp format, support classes,
//! multi-race weekends (e.g., MotoE), official tests, and unknown future formats without failing.

use gpterm_api::SessionKind;
use serde::{Deserialize, Serialize};

use crate::i18n::TextKey;

/// Which race starting grid a qualifying session determines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum GridTarget {
    /// Sets the starting grid for both Saturday's Sprint and Sunday's Grand Prix (2023–2026).
    UnifiedSprintAndGrandPrix,
    /// Sets Saturday's Tissot Sprint starting grid exclusively (2027+ Friday Sprint Qualifying).
    SprintOnly,
    /// Sets Sunday's Grand Prix starting grid exclusively (pre-2023, Moto2/Moto3, and 2027+ Saturday GP Q1/Q2).
    GrandPrixOnly,
}

/// Qualifying advancement cutoff metadata for visual separator lines in TUI/CLI tables.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct QualifyingCutoff {
    /// Number of riders advancing directly (e.g., `10` from `PR` to `Q2`, `2` from 2023–2026 `Q1` to `Q2`,
    /// or `12` from 2027+ all-rider `Q1` to `Q2`).
    pub direct_advancers: u8,
    /// Target phase label (e.g., `"Q2"`).
    pub target_phase: String,
}

/// Detected Grand Prix weekend structure derived dynamically from API sessions, season year, and class.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum WeekendFormat {
    /// Historical single qualifying session format (pre-2013).
    LegacyQualifying,
    /// Classic `FP1–FP4`, `Q1` (top 2 -> `Q2`), `Q2`, `WUP`, `RAC` with no Sprint (2013–2022 & Moto2/Moto3).
    ClassicQ1Q2,
    /// 2023–2026 Sprint Era v1: `FP1`, `PR` (top 10 -> `Q2`), `FP2`, `Q1` (top 2 -> `Q2`), `Q2` (unified grid), `SPR`, `WUP`, `RAC`.
    SprintUnifiedGrid2023,
    /// 2027+ Sprint Era v2 (850cc): `FP1`, `FP2` (non-qualif), Friday `SprintQualifying` (Sprint grid only),
    /// Saturday `FP3`, `Q1` (all riders, top 12 -> `Q2`), `Q2` (GP grid only), `SPR`, Sunday Pit Lane Sighting Laps (no MotoGP `WarmUp`), `RAC`.
    SprintSplitGrid2027,
    /// Multi-race weekend format (e.g., MotoE `RAC1` + `RAC2`).
    MultiRace,
    /// Official pre-season or post-season test event.
    Test,
    /// Unrecognized or future weekend structure — all API sessions still render cleanly in order.
    Dynamic,
}

impl WeekendFormat {
    /// Detects the [`WeekendFormat`] dynamically from observed session kinds, season year,
    /// category legacy ID (`3` = MotoGP), and test flag.
    pub fn detect(
        season_year: u16,
        category_legacy_id: Option<u32>,
        is_test_event: bool,
        sessions: &[(SessionKind, Option<u32>)],
    ) -> Self {
        if is_test_event || sessions.iter().all(|(kind, _)| *kind == SessionKind::Test) {
            return Self::Test;
        }

        let has_sprint_quali = sessions
            .iter()
            .any(|(kind, _)| *kind == SessionKind::SprintQualifying);
        let has_sighting_lap = sessions
            .iter()
            .any(|(kind, _)| *kind == SessionKind::SightingLap);
        let has_sprint = sessions
            .iter()
            .any(|(kind, _)| *kind == SessionKind::Sprint);
        let has_practice = sessions
            .iter()
            .any(|(kind, _)| *kind == SessionKind::Practice);
        let has_warmup = sessions
            .iter()
            .any(|(kind, _)| *kind == SessionKind::WarmUp);
        let race_count = sessions
            .iter()
            .filter(|(kind, _)| *kind == SessionKind::Race)
            .count();
        let quali_count = sessions
            .iter()
            .filter(|(kind, _)| *kind == SessionKind::Qualifying)
            .count();

        let is_motogp = category_legacy_id == Some(3);

        if has_sprint_quali
            || (season_year >= 2027 && is_motogp && (has_sprint || has_sighting_lap || !has_warmup))
        {
            return Self::SprintSplitGrid2027;
        }

        if has_sprint && (has_practice || quali_count >= 2 || season_year >= 2023) {
            return Self::SprintUnifiedGrid2023;
        }

        if race_count >= 2 {
            return Self::MultiRace;
        }

        if quali_count >= 2 {
            return Self::ClassicQ1Q2;
        }

        if quali_count == 1 && season_year < 2013 {
            return Self::LegacyQualifying;
        }

        Self::Dynamic
    }

    /// Returns the localized [`TextKey`] describing this weekend format.
    pub const fn label_key(self) -> TextKey {
        match self {
            Self::LegacyQualifying => TextKey::FormatLegacyQualifying,
            Self::ClassicQ1Q2 => TextKey::FormatClassicQ1Q2,
            Self::SprintUnifiedGrid2023 => TextKey::FormatSprintUnified2023,
            Self::SprintSplitGrid2027 => TextKey::FormatSprintSplit2027,
            Self::MultiRace => TextKey::FormatMultiRace,
            Self::Test => TextKey::FormatTest,
            Self::Dynamic => TextKey::FormatDynamic,
        }
    }

    /// Returns the qualifying advancement cutoff line for a given session kind + number, if applicable.
    pub fn qualifying_cutoff(
        self,
        kind: &SessionKind,
        number: Option<u32>,
    ) -> Option<QualifyingCutoff> {
        match (self, kind, number) {
            (Self::SprintUnifiedGrid2023, SessionKind::Practice, _) => Some(QualifyingCutoff {
                direct_advancers: 10,
                target_phase: "Q2".to_owned(),
            }),
            (Self::SprintUnifiedGrid2023 | Self::ClassicQ1Q2, SessionKind::Qualifying, Some(1)) => {
                Some(QualifyingCutoff {
                    direct_advancers: 2,
                    target_phase: "Q2".to_owned(),
                })
            }
            (Self::SprintSplitGrid2027, SessionKind::Qualifying, Some(1)) => {
                Some(QualifyingCutoff {
                    direct_advancers: 12,
                    target_phase: "Q2".to_owned(),
                })
            }
            _ => None,
        }
    }

    /// Returns which starting grid a qualifying session determines under this weekend format.
    pub const fn grid_target(self, kind: &SessionKind) -> Option<GridTarget> {
        match (self, kind) {
            (Self::SprintSplitGrid2027, SessionKind::SprintQualifying) => {
                Some(GridTarget::SprintOnly)
            }
            (
                Self::SprintSplitGrid2027
                | Self::ClassicQ1Q2
                | Self::LegacyQualifying
                | Self::MultiRace,
                SessionKind::Qualifying,
            ) => Some(GridTarget::GrandPrixOnly),
            (Self::SprintUnifiedGrid2023, SessionKind::Qualifying) => {
                Some(GridTarget::UnifiedSprintAndGrandPrix)
            }
            _ => None,
        }
    }
}

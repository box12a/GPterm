# GPterm Pre-Release Validation & Counter-Audit Checklist (`v0.1.0`)

Use this checklist before merging `develop` into `main` and tagging a stable release. It combines deterministic automated checks, live MotoGP API smoke tests, off-season/manual TUI & CLI scenarios, cross-platform terminal verification, and final Git hygiene checks.

---

## 1. Automated Quality Gates (Zero Warnings, Zero Panics)

Run every command from the workspace root — **all must exit `0`**:

```bash
# 1. Formatting (strict rustfmt)
cargo fmt --all -- --check

# 2. Lints (strict pedantic + deny unwrap/expect/panic/todo/unimplemented/dbg/unsafe)
cargo clippy --workspace --all-targets --all-features -- -D warnings

# 3. Deterministic unit, wiremock, CLI, and Ratatui TestBackend suite
cargo test --workspace

# 4. Rustdoc compilation check (missing docs / broken intra-doc links)
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps

# 5. Crate boundary check — gpterm-core MUST stay 100% free of TUI/CLI/GUI/OpenSSL deps
#    Expected output: "CLEAN"
cargo tree -p gpterm-core --offline -e normal \
  | grep -iE 'ratatui|crossterm|clap|openssl|native-tls|image|resvg|open' || echo "CLEAN"

# 6. Pure-Rust TLS check — workspace MUST NOT pull OpenSSL or native-tls
#    Expected output: "PURE_RUSTLS_OK"
cargo tree --workspace --offline -e normal \
  | grep -iE 'openssl|native-tls' || echo "PURE_RUSTLS_OK"

# 7. Release binary build & basic invocation
cargo build --release --locked
./target/release/gpterm --version
./target/release/gpterm --help
```

### Key Off-Season Deterministic Regression Tests Covered in `cargo test --workspace`

- **Live Timing State Transitions (`LIVE → RED FLAG / INTERRUPTED / DELAYED → FINISHED`)**:
  - `live_polling_stays_active_across_red_flag_interrupted_and_delayed_until_finished` (`gpterm-tui`)
  - `cli_live_renders_red_flag_interrupted_and_delayed_badges_accurately` (`gpterm`)
- **Standby Wake-Up Past Scheduled Start (`T+0:01` delayed green light + post-chequered Standby)**:
  - `live_polling_stays_awake_past_scheduled_start_and_sleeps_when_slot_confirmed_finished` (`gpterm-core`)
- **UTF-8 & Partial/Null Pulselive API Resilience**:
  - `parse_hex_never_panics_on_multibyte_utf8_inputs` (`gpterm-core`)
  - `deserializes_explicit_null_blocks_in_live_timing_results_and_broadcast_payloads` (`gpterm-api`)
- **Disk Cache Concurrency, Lightweight Live Polling & Async Races**:
  - `disk_cache_handles_concurrent_writes_and_touch_without_enoent_or_corruption` (`gpterm-core`)
  - `live_timing_poll_does_not_fetch_event_grid_or_rider_roster_every_tick` (`gpterm-core`)
  - `service_with_policy_allows_one_shot_force_refresh_without_mutating_base_service` (`gpterm-core`)
  - `out_of_order_async_responses_and_transient_history_errors_are_handled_safely` (`gpterm-tui`)
  - `tab_switch_clears_abandoned_pending_select_and_refresh_sets_one_shot_force_flag` (`gpterm-tui`)
- **Category Reconciliation, Bounded RAM Image/Braille Cache & Linear `FlagSafeBackend`**:
  - `stepping_from_moto2_2026_to_single_category_2027_does_not_trap_category_selection` (`gpterm-tui`)
  - `in_memory_image_cache_enforces_upper_bound_and_caches_braille_frames` (`gpterm-tui`)
  - `flag_safe_backend_draw_scales_linearly_on_large_frame_and_preserves_flag_wipe` (`gpterm-tui`)
  - `live_view_cross_links_use_event_short_name_and_live_season` (`gpterm-tui`)
  - `teams_handles_motoe_category_without_category_not_found_error` (`gpterm-core`)
- **Cross-Platform Portability**:
  - `color_mode_detect_handles_windows_terminal_apple_terminal_foot_rio_and_no_color` (`gpterm-tui`)
  - `open_file_in_system_viewer_errors_cleanly_on_missing_path` (`gpterm-tui`)
  - `restore_terminal_best_effort_is_idempotent_when_inactive` (`gpterm-tui`)

---

## 2. Live MotoGP Pulselive API Smoke Tests (Requires Network)

Verify live compatibility against `https://api.motogp.pulselive.com`:

```bash
# Run ignored live API smoke test
cargo test --workspace -- --ignored --nocapture

# Verify CLI subcommands across Table, JSON, CSV, and EN/FR locales
./target/release/gpterm live --cli
./target/release/gpterm live --json | head -n 40
./target/release/gpterm standings riders --season 2025 --cli
./target/release/gpterm standings teams --season 2025 --cli
./target/release/gpterm standings constructors --season 2025 --cli
./target/release/gpterm standings bmw --season 2025 --cli
./target/release/gpterm standings riders --season 2025 --format csv | head -n 10
./target/release/gpterm calendar --season 2025 --tests --cli
./target/release/gpterm event THA --season 2025 --cli
./target/release/gpterm session RAC --event THA --season 2025 --cli
./target/release/gpterm riders --season 2025 --cli
./target/release/gpterm teams --season 2025 --cli
./target/release/gpterm teams --season 2025 --category MotoE --cli
./target/release/gpterm --lang fr standings riders --season 2025 --cli
```

---

## 3. Manual Interactive TUI, Cache, Memory & Concurrency Scenarios

| ID | Scenario | Steps | Expected Result |
| :-: | :--- | :--- | :--- |
| **M1** | **Cold Startup Cache Race** | Run `gpterm cache clear`, then launch `gpterm`. | Zero `ENOENT` or corrupted JSON errors despite concurrent `Metadata` + initial view fetches; `gpterm cache info` reports populated entries. |
| **M2** | **Strict Offline Mode** | After browsing Standings/Calendar/Riders, run `gpterm --offline standings riders --cli` and `gpterm --offline live --cli`. Also press `r` inside `gpterm --offline`. | Cached views succeed (exit `0`); `live --offline` returns a clean offline error; pressing `r` in `--offline` TUI never triggers network calls or CPU spikes. |
| **M3** | **One-Shot `r` vs `--refresh`** | Open `gpterm --dev` (Dev Mode). Press `r` on Standings → observe `HTTP 200`, then switch tabs → observe `CACHE`. Next launch `gpterm --refresh --dev` → initial load fetches `HTTP 200`, subsequent tab clicks reuse `CACHE`. | `r` forces a fresh fetch once (and retries failed images/history); `--refresh` no longer disables cache for the whole session. |
| **M4** | **Single-Category Season Step** | On `Standings` or `Riders` in `2026`, cycle `c` to `Moto2™`, then press `]` into `2027` (MotoGP-only). Repeat `2025 MotoE™ → 2026`. | Category reconciles automatically onto `MotoGP™` and reloads cleanly without getting trapped in `CategoryNotFound`. |
| **M5** | **Live `↗` Cross-Links & Abandon** | Visit `Standings 2025`, return to `Live`, click the Event `↗` link, then press `Backspace`. Next click a Rider `↗` link and immediately press `2` (`Standings`) before it finishes loading. | Event link opens the exact Live GP in its real season; abandoned jump clears `pending_select` with no spurious `Rider not on the grid` banner. |
| **M6** | **Bounded RAM & Idle CPU** | Browse 22 calendar circuits + 40+ rider portraits (both on a Kitty/Sixel/Rio HD terminal and a text/Braille terminal) while monitoring RSS and CPU (`htop` / Task Manager). | RSS plateaus cleanly (24-image LRU cap, single-mode storage); idle CPU on Live during 1s countdown and mouse hover remains near 0%. |
| **M7** | **Live Polling Efficiency (`D`)** | On `Live` with Dev Mode (`D`) open, trigger `r` or watch active polling ticks. | Only `/timing-gateway/livetiming-lite` fires every 3s; zero `/grid` 404 storms and zero `/riders`/`/teams` palette reloads per tick. |
| **M8** | **Graceful Signal Cleanup** | Launch `gpterm` in one terminal; from another terminal run `kill -TERM $(pgrep gpterm)` (and test `SIGHUP` via closing a tmux pane). | Process exits cleanly; raw mode disabled, main screen restored, cursor visible, mouse capture & OSC 22 reset. |
| **M9** | **HD Zoom (`z`) & OS Viewer (`o`)** | Press `z` and `o` on `Live`, `Event`, `Riders`, and `Teams`. On Linux/macOS run `ps aux \| grep defunct`. | Image opens in default OS viewer without corrupting the TUI and with zero `<defunct>` zombie child processes. |
| **M10** | **EN/FR i18n, Help & Piping** | Toggle `L` across all 5 tabs + `?` help overlay; run `gpterm standings riders --season 2025 \| cat` (non-TTY). | Zero untranslated/corrupted labels; piped stdout automatically switches to plain CLI mode. |

---

## 4. Cross-Platform Matrix Verification

- **Linux (Wayland / X11 — Kitty, Rio, Foot, Ghostty, Alacritty, tmux)**:
  - TrueColor badges & transparent background, Kitty/Sixel HD or 2×4 Braille maps, zero Regional Indicator flag ghosting on scroll, `o` detached without zombies, `SIGTERM`/`SIGHUP` restores terminal.
- **Windows (Windows Terminal + PowerShell / ConHost)**:
  - `WT_SESSION` resolves to `TrueColor` (24-bit team colors), `o` launches via Win32 `ShellExecuteW` (works with spaces and `%` in paths), `Ctrl+C` restores terminal cleanly, `--no-images` / `--no-color` clean.
- **macOS (`Terminal.app` vs `iTerm2` / `Ghostty` / `WezTerm`)**:
  - `Terminal.app` (`TERM_PROGRAM=Apple_Terminal`) auto-falls back to `Ansi256` without broken TrueColor escapes; `iTerm2` uses `TrueColor` + HD images; `o` opens files in Preview.
- **BSD (FreeBSD / OpenBSD)**:
  - Builds cleanly with pure-Rust `rustls` (zero OpenSSL dependency), POSIX `SIGTERM`/`SIGHUP` handling, `COLORTERM`/`TERM` detection.

---

## 5. Final Git Counter-Audit Before Merging `develop → main`

```bash
# Inspect integration history on develop
git log --oneline --graph --decorate -n 20 develop

# Verify Conventional Commits and Journal-Ref trailers
git log --format="%h %s%n%b---" -n 10 develop

# Verify zero panic-prone macros in production sources
git grep -nE 'unwrap\(|expect\(|panic!\(|todo!\(|unimplemented!\(|dbg!\(' crates/*/src/

# Verify zero accidental local filesystem paths in tracked files
git grep -nE '/home/|/media/|C:\\' . ':!.agents/journal/*'
```

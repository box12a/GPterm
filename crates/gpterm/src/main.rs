//! GPterm CLI and TUI binary entry point.

fn main() {
    let title = gpterm_tui::app_title();
    let api_base = gpterm_core::default_api_base_url();
    println!("{title} initialized (API base: {api_base})");
}

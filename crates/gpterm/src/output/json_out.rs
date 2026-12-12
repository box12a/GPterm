//! JSON stdout serialization helper for `--json` and `--format json`.

use std::io::Write;

use anyhow::Result;
use serde::Serialize;

/// Writes a pretty-printed JSON representation of `value` followed by a trailing newline.
pub fn write_json<T: Serialize, W: Write>(writer: &mut W, value: &T) -> Result<()> {
    serde_json::to_writer_pretty(&mut *writer, value)?;
    writeln!(writer)?;
    Ok(())
}

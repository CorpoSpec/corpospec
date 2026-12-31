//! Embed a computed private report without loading scripts from its input.
//! Preserve existing files and publish only complete output.
use anyhow::{Context, Result};
use std::{io::Write as _, path::Path};

pub(crate) fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}')
}

pub(crate) fn write<T: serde::Serialize>(template: &str, report: &T, path: &Path) -> Result<()> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut output = tempfile::NamedTempFile::new_in(parent)?;
    let mut file = std::io::BufWriter::new(&mut output);
    let (start, end) = template
        .split_once("<!--DATA-->")
        .context("Missing report template marker.")?;
    // Embed the computed report only. Preserve its exact JSON values while
    // preventing script termination and invisible direction changes in source.
    let json = serde_json::to_string(report)?;
    file.write_all(start.as_bytes())?;
    let mut mark = 0;
    for (index, c) in json.char_indices() {
        if unsafe_char(c) || matches!(c, '<' | '>' | '&') {
            file.write_all(&json.as_bytes()[mark..index])?;
            write!(file, "\\u{:04x}", c as u32)?;
            mark = index + c.len_utf8();
        }
    }
    file.write_all(&json.as_bytes()[mark..])?;
    file.write_all(end.as_bytes())?;
    file.flush()?;
    drop(file);
    output
        .persist_noclobber(path)
        .context("Choose a new file for the private report.")?;
    Ok(())
}

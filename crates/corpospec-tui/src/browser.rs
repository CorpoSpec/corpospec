//! Indexed once per reload. The same row IDs drive rendering, search and navigation.
use corpospec_types::foundation::{MAX_EXACT, MAX_SCALE};
use crossterm::event::KeyCode;
use serde_json::Value;
use std::{
    collections::{BTreeMap, HashSet},
    ops::Range,
};

#[derive(Debug)]
pub(crate) struct Row {
    pub key: String,
    pub pointer: String,
    pub value: String,
    pub depth: usize,
    pub parent: Option<usize>,
    pub branch: bool,
    pub end: usize,
    pub array: bool,
    measurement: Option<String>,
    search: String,
}

impl Row {
    pub fn preview(&self) -> &str {
        self.measurement
            .as_deref()
            .unwrap_or(&self.value)
            .lines()
            .next()
            .unwrap_or_default()
    }
}

// Show the interpretation alongside the original coefficient. Do not infer a
// currency, unit or scale from records higher up the tree.
fn measurement(value: &Value) -> Option<String> {
    let m = value.as_object()?;
    if m.len() != 3 {
        return None;
    }
    let scale = m.get("scale")?.as_u64()?;
    let (n, unit) = if let Some(minor) = m.get("minor") {
        let code = m.get("currency")?.as_str()?;
        if code.len() != 3 || !code.bytes().all(|b| b.is_ascii_uppercase()) {
            return None;
        }
        (minor.as_i64()?, code)
    } else {
        (m.get("units")?.as_i64()?, m.get("unit")?.as_str()?)
    };
    if scale > MAX_SCALE.into()
        || n.unsigned_abs() > MAX_EXACT as u64
        || unit.trim().is_empty()
        || unit.chars().count() > 64
        || unit.contains(crate::ui::unsafe_character)
    {
        return None;
    }
    let mut digits = format!("{:0width$}", n.unsigned_abs(), width = scale as usize + 1);
    if scale > 0 {
        digits.insert(digits.len() - scale as usize, '.');
    }
    let sign = if n < 0 { "-" } else { "" };
    Some(format!("{sign}{digits} {unit} · scale {scale}"))
}

/// Return row IDs within one scope. A complete pointer selects one row, even
/// when another key starts the same way (e.g. /unit and /units).
pub(crate) fn matches(rows: &[Row], scope: Range<usize>, query: &str, root: &str) -> Vec<usize> {
    if query.is_empty() {
        return scope.collect();
    }
    let needle = query.to_lowercase();
    if query.starts_with('/') {
        if let Some(hit) = scope.clone().find(|&i| {
            let path = &rows[i].pointer;
            path == query || path.strip_prefix(root) == Some(query)
        }) {
            return vec![hit];
        }
        return scope
            .filter(|&i| {
                let path = &rows[i].pointer;
                let local = path.strip_prefix(root).unwrap_or(path);
                local.to_lowercase().contains(&needle)
            })
            .collect();
    }
    let mut hits: Vec<_> = scope
        .filter(|&i| rows[i].search.contains(&needle))
        .collect();
    // Keep exact keys ahead of free-text mentions in the scope model.
    hits.sort_by_key(|&i| rows[i].key.to_lowercase() != needle);
    hits
}

#[derive(Debug, Default)]
pub struct DataBrowserState {
    pub expanded: HashSet<String>,
    pub cursor: usize,
    pub scroll: u16,
    pub(crate) rows: Vec<Row>,
    pub(crate) visible: Vec<usize>,
    pub(crate) documents: BTreeMap<String, usize>,
    pub(crate) excluded: usize,
    pub(crate) unmapped: usize,
    pub(crate) query: Option<String>,
    pub(crate) reading: bool,
    pub(crate) links: crate::links::Inspector,
    saved: (usize, bool, u16),
}

impl DataBrowserState {
    pub(crate) fn load(
        &mut self,
        source: Value,
        report: Option<Value>,
        inventory: Value,
    ) -> Result<(), String> {
        // A long map key can appear in the pointer for thousands of children.
        // Charge the generated index itself and only publish complete trees.
        let mut budget = 128 * 1024 * 1024;
        let mut rows = Vec::new();
        Self::index(&mut rows, &mut budget, "YAML", "", &source, None)?;
        let yaml_end = rows.len();
        if let Some(report) = report {
            Self::index(&mut rows, &mut budget, "Report", "", &report, None)?;
        }
        Self::index(&mut rows, &mut budget, "Inventory", "", &inventory, None)?;
        self.links.bind(&rows[..yaml_end]);
        self.rows = rows;
        self.expanded.insert("/YAML".into());
        self.refresh();
        self.cursor = usize::from(self.visible.len() > 1);
        Ok(())
    }

    fn index(
        rows: &mut Vec<Row>,
        budget: &mut usize,
        key: &str,
        path: &str,
        value: &Value,
        parent: Option<usize>,
    ) -> Result<(), String> {
        let pointer = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
        let summary = match value {
            Value::Array(a) => format!("[{}]", a.len()),
            Value::Object(m) => format!("{{{}}}", m.len()),
            Value::String(s) => s.clone(),
            _ => value.to_string(),
        };
        let idx = rows.len();
        let search = format!("{key} {summary}").to_lowercase();
        let measurement = measurement(value);
        let charge = size_of::<Row>()
            + key.len()
            + pointer.len()
            + summary.len()
            + search.len()
            + measurement.as_ref().map_or(0, String::len);
        *budget = budget.checked_sub(charge).ok_or(
            "Data browser index exceeds 128 MiB. Check large records and long field names.",
        )?;
        rows.push(Row {
            key: key.into(),
            pointer: pointer.clone(),
            search,
            measurement,
            value: summary,
            depth: parent.map_or(0, |i| rows[i].depth + 1),
            parent,
            branch: false,
            array: value.is_array(),
            end: 0,
        });
        match value {
            Value::Object(m) => {
                for (k, v) in m {
                    Self::index(rows, budget, k, &pointer, v, Some(idx))?;
                }
            }
            Value::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    Self::index(rows, budget, &i.to_string(), &pointer, v, Some(idx))?;
                }
            }
            _ => {}
        }
        rows[idx].end = rows.len();
        rows[idx].branch = rows.len() > idx + 1;
        Ok(())
    }

    pub(crate) fn selected(&self) -> Option<&Row> {
        self.visible.get(self.cursor).map(|&i| &self.rows[i])
    }
    pub(crate) fn context<'a>(&'a self, row: &'a Row) -> Option<&'a str> {
        row.measurement
            .as_deref()
            .or_else(|| self.rows.get(row.parent?)?.measurement.as_deref())
    }
    fn refresh(&mut self) {
        if let Some(query) = self.query.as_deref().filter(|s| !s.is_empty()) {
            self.visible = matches(&self.rows, 0..self.rows.len(), query, "");
        } else {
            self.visible.clear();
            let mut i = 0;
            while i < self.rows.len() {
                let row = &self.rows[i];
                self.visible.push(i);
                i = if self.expanded.contains(&row.pointer) {
                    i + 1
                } else {
                    row.end
                };
            }
        }
        self.cursor = self.cursor.min(self.visible.len().saturating_sub(1));
        self.scroll = 0;
    }
    fn reveal(&mut self, idx: usize) {
        let mut parent = self.rows[idx].parent;
        while let Some(p) = parent {
            self.expanded.insert(self.rows[p].pointer.clone());
            parent = self.rows[p].parent;
        }
        self.refresh();
        self.cursor = self.visible.binary_search(&idx).unwrap_or_default();
    }
    fn focus(&mut self, idx: usize) {
        self.links.close();
        self.query = None;
        self.reading = false;
        if self.rows[idx].branch {
            self.expanded.insert(self.rows[idx].pointer.clone());
        }
        self.reveal(idx);
    }
    /// Focus an exact source field from the loaded typed snapshot. The record
    /// is its canonical relative filename and the pointer is document-relative.
    /// Missing records and fields leave the current selection unchanged.
    pub fn focus_source(&mut self, record: &str, pointer: &str) -> bool {
        let Some(idx) = self.links.resolve(&self.rows, record, pointer) else {
            return false;
        };
        self.focus(idx);
        true
    }
    pub(crate) fn open(&mut self, path: &str) {
        if let Some(idx) = self.rows.iter().position(|row| row.pointer == path) {
            self.focus(idx);
        } else {
            self.links.close();
            self.query = None;
            self.reading = false;
            self.refresh();
        }
    }
    pub(crate) fn search(&mut self) {
        self.links.close();
        if self.query.is_none() {
            self.saved = (self.cursor, self.reading, self.scroll);
        }
        self.query = Some(String::new());
        self.reading = false;
        self.refresh();
    }
    pub(crate) fn key(&mut self, code: KeyCode) {
        use KeyCode::*;
        if self.links.active {
            self.links.key(code, &self.rows);
            return;
        }
        if code == Tab || (code == Char('l') && self.query.is_none()) {
            self.links
                .open(self.visible.get(self.cursor).copied(), &self.rows);
            return;
        }
        if let Some(q) = &mut self.query {
            match code {
                Esc => {
                    self.query = None;
                    self.cursor = self.saved.0;
                    self.refresh();
                    self.reading = self.saved.1;
                    self.scroll = self.saved.2;
                    return;
                }
                Enter => {
                    if let Some(&idx) = self.visible.get(self.cursor) {
                        self.query = None;
                        self.reveal(idx);
                    }
                    return;
                }
                Backspace => {
                    q.pop();
                    self.cursor = 0;
                    self.refresh();
                    return;
                }
                Char(c) if !crate::ui::unsafe_character(c) && q.len() + c.len_utf8() <= 256 => {
                    q.push(c);
                    self.cursor = 0;
                    self.refresh();
                    return;
                }
                Up | Down | PageUp | PageDown | Home | End => {}
                _ => return,
            }
        }
        if let Char(c @ ('y' | 'a' | 'i')) = code {
            self.open(match c {
                'y' => "/YAML",
                'a' => "/Report",
                _ => "/Inventory/roots",
            });
            return;
        }
        if self.reading {
            match code {
                Esc | Enter | Left => {
                    self.reading = false;
                    self.scroll = 0;
                }
                Down | Char('j') => self.scroll = self.scroll.saturating_add(1),
                Up | Char('k') => self.scroll = self.scroll.saturating_sub(1),
                PageDown => self.scroll = self.scroll.saturating_add(8),
                PageUp => self.scroll = self.scroll.saturating_sub(8),
                Home => self.scroll = 0,
                _ => {}
            }
            return;
        }
        let max = self.visible.len().saturating_sub(1);
        match code {
            Down | Char('j') => self.cursor = (self.cursor + 1).min(max),
            Up | Char('k') => self.cursor = self.cursor.saturating_sub(1),
            PageDown => self.cursor = (self.cursor + 8).min(max),
            PageUp => self.cursor = self.cursor.saturating_sub(8),
            Home => self.cursor = 0,
            End => self.cursor = max,
            Enter | Right | Left => {
                let Some(&idx) = self.visible.get(self.cursor) else {
                    return;
                };
                let row = &self.rows[idx];
                let expanded = self.expanded.contains(&row.pointer);
                if code == Left && !expanded {
                    if let Some(parent) = row.parent {
                        self.reveal(parent)
                    }
                } else if !row.branch {
                    self.reading = true;
                } else if code == Right && expanded {
                    self.cursor = (self.cursor + 1).min(max);
                } else {
                    if expanded {
                        self.expanded.remove(&row.pointer);
                    } else {
                        self.expanded.insert(row.pointer.clone());
                    }
                    self.refresh();
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn structured_values_require_an_explicit_unambiguous_scale_and_unit() {
        for (v, text) in [
            (
                json!({"minor": -5, "scale": 2, "currency": "USD"}),
                "-0.05 USD · scale 2",
            ),
            (
                json!({"units": 1250, "scale": 3, "unit": "kg"}),
                "1.250 kg · scale 3",
            ),
            (
                json!({"units": MAX_EXACT, "scale": 9, "unit": "g"}),
                "9007199.254740991 g · scale 9",
            ),
        ] {
            assert_eq!(measurement(&v).as_deref(), Some(text));
        }
        for v in [
            json!({"minor": 1, "currency": "USD"}),
            json!({"units": 1, "scale": 2, "currency": "EUR"}),
            json!({"units": 1, "scale": 2, "unit": "kg", "currency": "EUR"}),
            json!({"units": 1, "scale": 2, "unit": "\u{202e}kg"}),
            json!({"units": 1, "scale": 10, "unit": "kg"}),
            json!({"minor": "5", "scale": 2, "currency": "USD"}),
            json!({"minor": i64::MIN, "scale": 2, "currency": "USD"}),
        ] {
            assert!(measurement(&v).is_none(), "{v}");
        }
    }

    #[test]
    fn repeated_parent_keys_consume_the_browser_index_budget() {
        let mut rows = Vec::new();
        let mut budget = 4096;
        let records = json!({("k".repeat(512)): vec![false; 100]});
        let error = DataBrowserState::index(&mut rows, &mut budget, "YAML", "", &records, None)
            .expect_err("child pointers must be charged");
        assert!(error.contains("index exceeds"));
        assert!(rows.len() < 10);
    }

    #[test]
    fn scope_mentions_do_not_hide_matching_field_names() {
        let mut b = DataBrowserState::default();
        b.load(
            json!({"model":["risks.mitigation"],"risk":{"mitigation":"check"}}),
            None,
            json!({}),
        )
        .unwrap();
        b.search();
        for c in "Mitigation".chars() {
            b.key(KeyCode::Char(c));
        }
        assert_eq!(b.selected().unwrap().value, "check");
        b.key(KeyCode::Down);
        assert_eq!(b.selected().unwrap().value, "risks.mitigation");
    }
    #[test]
    fn escaped_key_paths_are_distinct_and_unicode_search_preserves_full_values() {
        let mut b = DataBrowserState::default();
        let original = format!("{}é漢字\nsecond line", "x".repeat(76));
        b.load(
            json!({"a/b":{"~value":original},"a":{"b":{"~value":false}}}),
            None,
            json!({}),
        )
        .unwrap();
        b.search();
        for c in "é漢字".chars() {
            b.key(KeyCode::Char(c));
        }
        b.key(KeyCode::Enter);
        let hit = b.selected().expect("nested value");
        assert_eq!(hit.pointer, "/YAML/a~1b/~0value");
        assert_eq!(hit.value, original);
        b.key(KeyCode::Enter);
        b.key(KeyCode::PageDown);
        b.search();
        for c in "/YAML/a~1b/~0value".chars() {
            b.key(KeyCode::Char(c));
        }
        assert_eq!(b.visible.len(), 1);
        assert_eq!(b.selected().unwrap().value, original);
        b.key(KeyCode::Esc);
        assert!(b.reading && b.scroll == 8);
        b.open("/YAML/a/b");
        b.key(KeyCode::Right);
        assert_eq!(b.selected().expect("other value").value, "false");
    }
}

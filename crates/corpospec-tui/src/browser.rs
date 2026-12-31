//! Indexed once per reload. The same row IDs drive rendering, search and navigation.
use crossterm::event::KeyCode;
use serde_json::Value;
use std::collections::{BTreeMap, HashSet};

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
    search: String,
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
    saved: usize,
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
        let charge = size_of::<Row>() + key.len() + pointer.len() + summary.len() + search.len();
        *budget = budget.checked_sub(charge).ok_or(
            "Data browser index exceeds 128 MiB. Check large records and long field names.",
        )?;
        rows.push(Row {
            key: key.into(),
            pointer: pointer.clone(),
            search,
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
    fn refresh(&mut self) {
        self.visible.clear();
        let needle = self.query.as_deref().unwrap_or_default().to_lowercase();
        let mut i = 0;
        while i < self.rows.len() {
            let row = &self.rows[i];
            if needle.is_empty()
                || row.search.contains(&needle)
                || (needle.starts_with('/') && row.pointer.to_lowercase().contains(&needle))
            {
                self.visible.push(i);
            }
            i = if needle.is_empty() && !self.expanded.contains(&row.pointer) {
                row.end
            } else {
                i + 1
            };
        }
        if !needle.is_empty() {
            // An exact key should appear before free-text mentions of that
            // key in the scope model. Keep other hits in document order.
            self.visible
                .sort_by_key(|&i| self.rows[i].key.to_lowercase() != needle);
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
    pub(crate) fn open(&mut self, path: &str) {
        self.links.close();
        self.query = None;
        self.reading = false;
        if let Some(idx) = self.rows.iter().position(|row| row.pointer == path) {
            self.expanded.insert(path.into());
            self.reveal(idx);
        } else {
            self.refresh();
        }
    }
    pub(crate) fn search(&mut self) {
        self.links.close();
        self.saved = self.cursor;
        self.query = Some(String::new());
        self.reading = false;
        self.scroll = 0;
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
                    self.cursor = self.saved;
                    self.refresh();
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
                Char(c) if !crate::ui::unsafe_character(c) && q.len() < 256 => {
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
        b.open("/YAML/a/b");
        b.key(KeyCode::Right);
        assert_eq!(b.selected().expect("other value").value, "false");
    }
}

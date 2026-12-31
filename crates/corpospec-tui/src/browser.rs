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
    end: usize,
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
    saved: usize,
}

impl DataBrowserState {
    pub(crate) fn load(&mut self, source: Value, report: Option<Value>, inventory: Value) {
        self.index("YAML", "", &source, None, 0);
        if let Some(report) = report {
            self.index("Report", "", &report, None, 0);
        }
        self.index("Inventory", "", &inventory, None, 0);
        self.expanded.insert("/YAML".into());
        self.refresh();
        self.cursor = usize::from(self.visible.len() > 1);
    }

    fn index(&mut self, key: &str, path: &str, value: &Value, parent: Option<usize>, depth: usize) {
        let pointer = format!("{path}/{}", key.replace('~', "~0").replace('/', "~1"));
        let summary = match value {
            Value::Array(a) => format!("[{}]", a.len()),
            Value::Object(m) => format!("{{{}}}", m.len()),
            Value::String(s) => s.clone(),
            _ => value.to_string(),
        };
        let idx = self.rows.len();
        self.rows.push(Row {
            key: key.into(),
            pointer: pointer.clone(),
            search: format!("{key} {summary}").to_lowercase(),
            value: summary,
            depth,
            parent,
            branch: false,
            end: 0,
        });
        match value {
            Value::Object(m) => {
                for (k, v) in m {
                    self.index(k, &pointer, v, Some(idx), depth + 1)
                }
            }
            Value::Array(a) => {
                for (i, v) in a.iter().enumerate() {
                    self.index(&i.to_string(), &pointer, v, Some(idx), depth + 1)
                }
            }
            _ => {}
        }
        self.rows[idx].end = self.rows.len();
        self.rows[idx].branch = self.rows.len() > idx + 1;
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
        self.saved = self.cursor;
        self.query = Some(String::new());
        self.reading = false;
        self.scroll = 0;
    }
    pub(crate) fn key(&mut self, code: KeyCode) {
        use KeyCode::*;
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
                Char(c) if !c.is_control() && q.len() < 256 => {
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
    fn scope_mentions_do_not_hide_matching_field_names() {
        let mut b = DataBrowserState::default();
        b.load(
            json!({"model":["risks.mitigation"],"risk":{"mitigation":"check"}}),
            None,
            json!({}),
        );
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
        );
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

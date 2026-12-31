//! A read-only view over the report's typed edges. Indices always refer to
//! this load's records and rows. No user-controlled string is opened as a path.
use crate::browser::Row;
use corpospec_report::{
    inventory::Snapshot,
    links::{Kind, Record, Report},
};
use crossterm::event::KeyCode;
use std::{collections::BTreeMap, ops::Range, sync::Arc};

#[derive(Debug)]
pub(crate) enum Relation {
    Outgoing(usize),
    Incoming(usize),
    Boundary(Kind, Option<String>),
}

impl Relation {
    pub fn neighbor(&self) -> Option<usize> {
        match self {
            Self::Outgoing(i) | Self::Incoming(i) => Some(*i),
            Self::Boundary(..) => None,
        }
    }
}

#[derive(Debug)]
pub(crate) struct Entry {
    pub relation: Relation,
    pub fields: Arc<[String]>,
}

#[derive(Debug)]
pub(crate) struct Node {
    pub record: Record,
    pub entries: Vec<Entry>,
    pub fields: Range<usize>,
    pub outgoing: usize,
    pub incoming: usize,
    pub broken: usize,
}

#[derive(Default, Debug)]
pub(crate) struct Visit {
    pub node: usize,
    pub edge: usize,
    pub field: Option<usize>,
    pub scroll: Option<u16>,
}

#[derive(Default, Debug)]
pub(crate) struct Inspector {
    pub active: bool,
    pub nodes: Vec<Node>,
    pub error: Option<String>,
    roots: BTreeMap<usize, usize>,
    history: Vec<Visit>,
}

impl Inspector {
    pub fn index(&mut self, snapshot: &Snapshot) {
        let report = match Report::all(snapshot) {
            Ok(report) => report,
            Err(error) => {
                self.error = Some(error.to_string());
                return;
            }
        };
        let mut ids = BTreeMap::new();
        for record in report.records {
            ids.insert(record.path.clone(), self.nodes.len());
            self.nodes.push(Node {
                record,
                entries: Vec::new(),
                fields: 0..0,
                outgoing: 0,
                incoming: 0,
                broken: 0,
            });
        }
        for link in report.links {
            let (Some(&source), Some(&target)) = (ids.get(&link.source), ids.get(&link.target))
            else {
                continue;
            };
            let fields: Arc<[String]> = link.fields.into();
            self.nodes[source].entries.push(Entry {
                relation: Relation::Outgoing(target),
                fields: fields.clone(),
            });
            self.nodes[source].outgoing += 1;
            self.nodes[target].entries.push(Entry {
                relation: Relation::Incoming(source),
                fields,
            });
            self.nodes[target].incoming += 1;
        }
        for node in &mut self.nodes {
            node.entries
                .sort_by_key(|e| matches!(e.relation, Relation::Incoming(_)));
        }
        for boundary in report.boundaries {
            if let Some(&id) = ids.get(&boundary.source) {
                let node = &mut self.nodes[id];
                node.broken += usize::from(boundary.kind.broken());
                node.entries.push(Entry {
                    relation: Relation::Boundary(boundary.kind, boundary.target),
                    fields: Arc::from([boundary.field]),
                });
            }
        }
    }

    /// Only actual document roots can anchor a visit. Nested fields whose
    /// names resemble IDs or filenames cannot impersonate another record.
    pub fn bind(&mut self, rows: &[Row]) {
        let paths: BTreeMap<_, _> = self
            .nodes
            .iter()
            .enumerate()
            .map(|(id, n)| (format!("/YAML/{}", n.record.path.replace('~', "~0")), id))
            .collect();
        for (i, row) in rows.iter().enumerate() {
            if let Some(&id) = paths.get(&row.pointer) {
                self.roots.insert(i, id);
                self.nodes[id].fields = i + 1..row.end;
            }
        }
    }

    pub fn current(&self) -> Option<(&Visit, &Node)> {
        let visit = self.history.last()?;
        Some((visit, self.nodes.get(visit.node)?))
    }

    pub fn open(&mut self, row: Option<usize>, rows: &[Row]) {
        self.active = true;
        let Some(row) = row else { return };
        let Some((&root, &id)) = self.roots.range(..=row).next_back() else {
            return;
        };
        let node = &self.nodes[id];
        if row >= node.fields.end {
            return;
        }
        let field = field_name(rows, root, row);
        let edge = node
            .entries
            .iter()
            .position(|entry| {
                !matches!(entry.relation, Relation::Incoming(_)) && entry.fields.contains(&field)
            })
            .unwrap_or_default();
        self.history.push(Visit {
            node: id,
            edge,
            ..Visit::default()
        });
    }

    pub fn close(&mut self) {
        self.history.clear();
        self.active = false;
    }

    pub fn key(&mut self, code: KeyCode, rows: &[Row]) {
        use KeyCode::*;
        if matches!(code, Tab | Char('l')) {
            self.close();
            return;
        }
        let Some(visit) = self.history.last_mut() else {
            if matches!(code, Esc | Left | Enter) {
                self.close();
            }
            return;
        };
        let node = &self.nodes[visit.node];
        if let Some(scroll) = &mut visit.scroll {
            match code {
                Esc | Left | Enter | Char(' ') => visit.scroll = None,
                Home => *scroll = 0,
                Up | Char('k') => *scroll = scroll.saturating_sub(1),
                Down | Char('j') => *scroll = scroll.saturating_add(1),
                PageDown => *scroll = scroll.saturating_add(8),
                PageUp => *scroll = scroll.saturating_sub(8),
                _ => {}
            }
            return;
        }
        if matches!(code, Esc | Left) {
            if visit.field.take().is_none() {
                self.history.pop();
                self.active = !self.history.is_empty();
            }
            return;
        }
        if code == Char('f') {
            visit.field = if visit.field.is_some() { None } else { Some(0) };
            return;
        }
        if let Some(field) = &mut visit.field {
            match code {
                Enter | Right | Char(' ') if rows.get(node.fields.start + *field).is_some() => {
                    visit.scroll = Some(0);
                }
                _ => move_cursor(field, node.fields.len(), code),
            }
            return;
        }
        match code {
            Char('o') if node.outgoing > 0 => visit.edge = 0,
            Char('i') if node.incoming > 0 => visit.edge = node.outgoing,
            Char('b') if node.entries.len() > node.outgoing + node.incoming => {
                visit.edge = node.outgoing + node.incoming;
            }
            Char(' ') => visit.scroll = Some(0),
            Enter | Right => {
                if let Some(target) = node
                    .entries
                    .get(visit.edge)
                    .and_then(|e| e.relation.neighbor())
                {
                    // Bound memory even when a user cycles repeatedly between two records.
                    if self.history.len() >= 64 {
                        self.history.remove(0);
                    }
                    self.history.push(Visit {
                        node: target,
                        ..Visit::default()
                    });
                }
            }
            _ => move_cursor(&mut visit.edge, node.entries.len(), code),
        }
    }
}

fn move_cursor(cursor: &mut usize, len: usize, code: KeyCode) {
    use KeyCode::*;
    let end = len.saturating_sub(1);
    *cursor = match code {
        Up | Char('k') => cursor.saturating_sub(1),
        Down | Char('j') => (*cursor + 1).min(end),
        PageUp => cursor.saturating_sub(8),
        PageDown => (*cursor + 8).min(end),
        Home => 0,
        End => end,
        _ => *cursor,
    };
}

// Match the reference visitor's field labels for preselection only. Navigation
// always uses the canonical record pair, independent of the displayed label.
fn field_name(rows: &[Row], root: usize, mut current: usize) -> String {
    let mut keys = Vec::new();
    while current > root {
        let row = &rows[current];
        let Some(parent) = row.parent else { break };
        keys.push((&row.key, rows[parent].array));
        current = parent;
    }
    let mut field = String::new();
    for (key, array) in keys.into_iter().rev() {
        if array {
            field.push_str(&format!("[{key}]"));
        } else if key.is_empty()
            || !key
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        {
            field.push_str(&format!("[{}]", serde_json::Value::String(key.clone())));
        } else {
            if !field.is_empty() {
                field.push('.');
            }
            field.push_str(key);
        }
    }
    field
}

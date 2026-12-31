//! A read-only view over the report's typed edges. Indices always refer to
//! this load's records and rows. No user-controlled string is opened as a path.
use crate::browser::{Row, matches};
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

impl Node {
    fn source_edge(&self, rows: &[Row], row: usize) -> Option<usize> {
        if !self.fields.contains(&row) {
            return None;
        }
        let name = field_name(rows, self.fields.start - 1, row);
        self.entries.iter().position(|entry| {
            !matches!(entry.relation, Relation::Incoming(_)) && entry.fields.contains(&name)
        })
    }

    fn source_offset(&self, rows: &[Row], edge: usize) -> Option<usize> {
        let entry = self.entries.get(edge)?;
        if matches!(entry.relation, Relation::Incoming(_)) {
            return None;
        }
        let name = entry.fields.first()?;
        self.fields
            .clone()
            .position(|row| field_name(rows, self.fields.start - 1, row) == *name)
    }
}

#[derive(Default, Debug)]
pub(crate) struct Visit {
    pub node: usize,
    pub edge: usize,
    pub field: Option<usize>,
    pub scroll: Option<u16>,
    // Keep an exact source selection even when several fields share a link.
    focus: Option<usize>,
}

/// A temporary search never changes the visit or the underlying Data filter
/// until Enter accepts a hit. Only one result list is retained across visits.
#[derive(Debug)]
pub(crate) struct FieldSearch {
    pub query: String,
    pub hits: Vec<usize>,
    pub cursor: usize,
}

#[derive(Default, Debug)]
pub(crate) struct Inspector {
    pub active: bool,
    pub nodes: Vec<Node>,
    pub error: Option<String>,
    pub filter: Option<FieldSearch>,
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

    pub fn resolve(&self, rows: &[Row], record: &str, pointer: &str) -> Option<usize> {
        let (&root, &id) = self
            .roots
            .iter()
            .find(|&(_, &id)| self.nodes[id].record.path == record)?;
        let prefix = &rows[root].pointer;
        (root..self.nodes[id].fields.end)
            .find(|&i| rows[i].pointer.strip_prefix(prefix) == Some(pointer))
    }

    pub fn selected_field(&self) -> Option<usize> {
        if let Some(filter) = &self.filter {
            return filter.hits.get(filter.cursor).copied();
        }
        let (visit, node) = self.current()?;
        node.fields.clone().nth(visit.field?)
    }

    pub fn open(&mut self, row: Option<usize>, rows: &[Row]) {
        self.active = true;
        let Some(row) = row else { return };
        let Some((_, &id)) = self.roots.range(..=row).next_back() else {
            return;
        };
        let node = &self.nodes[id];
        if row >= node.fields.end {
            return;
        }
        let edge = node.source_edge(rows, row);
        let focus = row.checked_sub(node.fields.start);
        self.history.push(Visit {
            node: id,
            edge: edge.unwrap_or_default(),
            // A plain scalar has no reference. Opening it should show the
            // selected value, not imply that the first link comes from it.
            field: focus.filter(|_| edge.is_none()),
            focus,
            ..Visit::default()
        });
    }

    pub fn close(&mut self) {
        self.filter = None;
        self.history.clear();
        self.active = false;
    }

    fn search(&mut self) {
        let Some((visit, node)) = self.current() else {
            return;
        };
        if node.fields.is_empty() {
            return;
        }
        self.filter = Some(FieldSearch {
            query: String::new(),
            cursor: visit.field.or(visit.focus).unwrap_or_default(),
            hits: node.fields.clone().collect(),
        });
    }

    fn filter_key(&mut self, code: KeyCode, rows: &[Row]) {
        use KeyCode::*;
        let Some(filter) = self.filter.as_mut() else {
            return;
        };
        let Some(visit) = self.history.last_mut() else {
            return;
        };
        let node = &self.nodes[visit.node];
        match code {
            Esc => {
                self.filter = None;
                return;
            }
            Enter => {
                if let Some(&row) = filter.hits.get(filter.cursor) {
                    visit.scroll = None;
                    visit.field = Some(row - node.fields.start);
                    self.filter = None;
                }
                return;
            }
            Backspace => {
                filter.query.pop();
            }
            Char(c)
                if !crate::ui::unsafe_character(c) && filter.query.len() + c.len_utf8() <= 256 =>
            {
                filter.query.push(c);
            }
            Up | Down | Home | End | PageDown | PageUp => {
                move_cursor(&mut filter.cursor, filter.hits.len(), code);
                return;
            }
            _ => return,
        }
        let root = &rows[node.fields.start - 1].pointer;
        filter.hits = matches(rows, node.fields.clone(), &filter.query, root);
        filter.cursor = 0;
    }

    pub fn key(&mut self, code: KeyCode, rows: &[Row]) {
        use KeyCode::*;
        if code == Tab || (code == Char('l') && self.filter.is_none()) {
            self.close();
            return;
        }
        if self.filter.is_some() {
            self.filter_key(code, rows);
            return;
        }
        if code == Char('/') {
            self.search();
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
        if matches!(code, Esc | Left | Char('f')) {
            if let Some(field) = visit.field.take() {
                if code == Char('f') {
                    if let Some(edge) = node.source_edge(rows, node.fields.start + field) {
                        visit.edge = edge;
                    }
                    visit.focus = Some(field);
                }
            } else if code == Char('f') {
                visit.field = visit
                    .focus
                    .or_else(|| node.source_offset(rows, visit.edge))
                    .or(Some(0));
            } else {
                self.history.pop();
                self.active = !self.history.is_empty();
            }
            return;
        }
        if let Some(field) = &mut visit.field {
            match code {
                Enter | Right | Char(' ') if *field < node.fields.len() => {
                    visit.scroll = Some(0);
                }
                _ => move_cursor(field, node.fields.len(), code),
            }
            return;
        }
        let previous = visit.edge;
        match code {
            Char('o') if node.outgoing > 0 => visit.edge = 0,
            Char('i') if node.incoming > 0 => visit.edge = node.outgoing,
            Char('b') if node.entries.len() > node.outgoing + node.incoming => {
                visit.edge = node.outgoing + node.incoming;
            }
            Char(' ') => visit.scroll = Some(0),
            Enter | Right => {
                if let Some(entry) = node.entries.get(visit.edge)
                    && let Some(target) = entry.relation.neighbor()
                {
                    // Incoming links describe fields on the other record.
                    // Select its outgoing edge back here, so f can show the
                    // source of the reference rather than the first field.
                    let edge = if matches!(entry.relation, Relation::Incoming(_)) {
                        self.nodes[target].entries.iter().position(|e|
                            matches!(e.relation, Relation::Outgoing(id) if id == visit.node)
                        ).unwrap_or_default()
                    } else {
                        0
                    };
                    // Bound memory even when a user cycles repeatedly between two records.
                    if self.history.len() >= 64 {
                        self.history.remove(0);
                    }
                    self.history.push(Visit {
                        node: target,
                        edge,
                        ..Visit::default()
                    });
                }
                return;
            }
            _ => move_cursor(&mut visit.edge, node.entries.len(), code),
        }
        if visit.edge != previous {
            visit.focus = None;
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

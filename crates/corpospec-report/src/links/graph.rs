use super::{Boundary, Direction, Kind, Link, Record, Report, Scope, Snapshot};
use anyhow::{Context, Result, ensure};
use corpospec_validate::{
    refs::validate_path_ref_shape,
    schemas::{SCHEMA_REF_ARTEFACT, SCHEMA_REF_SELF, all_schemas},
    visit_references,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type Pair<'a> = (&'a str, &'a str);
type Adjacency<'a> = BTreeMap<&'a str, Vec<&'a str>>;

// Edges borrow canonical paths. Charge repeated names against the output budget
// before allocating strings. An unusually long filename may have many references.
#[derive(Default)]
pub(super) struct Graph<'a> {
    aliases: BTreeMap<&'a str, &'a str>,
    typed: BTreeMap<&'a str, &'static str>,
    isolated: BTreeSet<&'a str>,
    fields: BTreeMap<Pair<'a>, BTreeSet<String>>,
    boundaries: BTreeSet<Boundary>,
}

pub(super) struct Query<'a> {
    from: &'a str,
    to: Option<&'a str>,
    direction: Direction,
    depth: u8,
}

fn displayable(s: &str) -> bool {
    !s.chars().any(|c| c.is_control() || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'))
}

struct Budget {
    fields: usize,
    bytes: usize,
}

impl Budget {
    fn charge(&mut self, size: usize) -> Result<()> {
        self.bytes = self
            .bytes
            .checked_sub(size)
            .context("Record link index exceeds 32 MiB.")?;
        Ok(())
    }
    fn field(&mut self, length: usize) -> Result<()> {
        self.fields = self
            .fields
            .checked_sub(1)
            .context("More than 100,000 reference fields.")?;
        self.charge(length + 192)
    }
}

impl<'a> Graph<'a> {
    fn register(&mut self, path: &'a str, id: Option<&'a str>) -> Result<()> {
        ensure!(
            displayable(path),
            "Control and text direction characters are not permitted in record filenames."
        );
        let stem = path
            .rsplit_once('.')
            .context("Expected a source filename.")?
            .0;
        // A filename is a valid query, but never a substitute for a PathRef.
        for key in [Some(stem), Some(path), id]
            .into_iter()
            .flatten()
            .filter(|s| !s.is_empty())
        {
            ensure!(
                self.aliases.insert(key, path).is_none_or(|old| old == path),
                "Ambiguous record ID or filename. Give each record a unique ID and file stem."
            );
        }
        Ok(())
    }

    pub(super) fn index(snapshot: &'a Snapshot) -> Result<Self> {
        ensure!(
            snapshot.inventory().invalid == 0,
            "At least one registered record is invalid. Run corpospec validate before tracing links."
        );
        let mut graph = Self::default();
        let mut budget = Budget {
            fields: 100_000,
            bytes: 32 * 1024 * 1024,
        };
        for (path, id) in &snapshot.local_records {
            graph.register(path, id.as_deref())?;
        }
        for (path, value) in snapshot.records() {
            budget.charge(path.len() + 128)?;
            graph.register(path, value.get("id").and_then(|v| v.as_str()))?;
            let slug = corpospec_types::root_for_path(path)
                .context("Unknown record type.")?
                .slug;
            graph.typed.insert(path, slug);
            graph.isolated.insert(path);
        }
        let schemas = all_schemas();
        for (source, value) in snapshot.records() {
            let slug = graph.typed[source];
            let strict =
                corpospec_types::root_by_slug(slug).is_some_and(|root| root.is_operating_record());
            let mut result = Ok(());
            visit_references(&schemas[slug], value, |field, raw, targets| {
                if result.is_err() || targets.is_empty() || targets.contains(&SCHEMA_REF_SELF) {
                    return;
                }
                let target = (!raw.contains(':'))
                    .then(|| graph.aliases.get(raw).copied())
                    .flatten();
                let actual = target.and_then(|p| graph.typed.get(p)).copied();
                let opaque = targets.contains(&SCHEMA_REF_ARTEFACT)
                    && (targets.len() == 1 || actual.is_none());
                let target = target.filter(|_| !opaque);
                if !displayable(field) {
                    result = Err(anyhow::anyhow!(
                        "Control and text direction characters are not permitted in reference field names."
                    ));
                    return;
                }
                result = budget.field(source.len() + field.len() + target.map_or(0, str::len));
                if result.is_err() {
                    return;
                }

                let kind = if opaque {
                    Kind::Artifact
                } else if validate_path_ref_shape(raw).is_err() {
                    Kind::InvalidReference
                } else if let (Some(path), Some(schema)) = (target, actual) {
                    if targets.contains(&schema) {
                        if source != path {
                            // Direction filters and failed routes can hide all
                            // edges on a connected record. Decide isolation
                            // on the whole company before narrowing the view.
                            graph.isolated.remove(source);
                            graph.isolated.remove(path);
                            graph
                                .fields
                                .entry((source, path))
                                .or_default()
                                .insert(field.to_owned());
                        }
                        return;
                    }
                    Kind::WrongType
                } else if strict {
                    Kind::RequiresLocalType
                } else if raw.contains(':') {
                    Kind::External
                } else if target.is_some() {
                    Kind::Local
                } else {
                    Kind::Missing
                };
                graph.boundaries.insert(Boundary {
                    source: source.to_owned(),
                    field: field.to_owned(),
                    kind,
                    target: target.map(str::to_owned),
                });
            });
            result?;
        }
        for path in &graph.isolated {
            // These names also appear in the report's record list.
            budget.charge(path.len() + 32)?;
        }
        Ok(graph)
    }

    fn resolve(&self, alias: &str) -> Result<&'a str> {
        self.aliases
            .get(alias)
            .copied()
            .filter(|p| self.typed.contains_key(p))
            .context("Choose a registered record by ID or company-relative filename.")
    }

    pub(super) fn scope(
        &self,
        from: &str,
        to: Option<&str>,
        direction: Direction,
        depth: u8,
    ) -> Result<Query<'a>> {
        let from = self.resolve(from)?;
        let to = to.map(|s| self.resolve(s)).transpose()?;
        ensure!(
            to != Some(from),
            "Choose two different records to trace a route."
        );
        Ok(Query {
            from,
            to,
            direction,
            depth,
        })
    }

    fn search(
        &self,
        query: &Query<'a>,
        incoming: bool,
        selection: &mut BTreeSet<Pair<'a>>,
    ) -> Option<Vec<&'a str>> {
        let mut next = Adjacency::new();
        for &(src, dst) in self.fields.keys() {
            let (here, there) = if incoming { (dst, src) } else { (src, dst) };
            next.entry(here).or_default().push(there);
        }
        let mut predecessor = BTreeMap::from([(query.from, query.from)]);
        let mut queue = VecDeque::from([(query.from, 0)]);
        while let Some((here, distance)) = queue.pop_front() {
            if distance == query.depth {
                continue;
            }
            for &there in next.get(here).into_iter().flatten() {
                if query.to.is_none() {
                    selection.insert(if incoming {
                        (there, here)
                    } else {
                        (here, there)
                    });
                }
                if let std::collections::btree_map::Entry::Vacant(slot) = predecessor.entry(there) {
                    slot.insert(here);
                    if query.to == Some(there) {
                        let mut route = vec![there];
                        let mut current = there;
                        while current != query.from {
                            current = predecessor[current];
                            route.push(current);
                        }
                        route.reverse();
                        return Some(route);
                    }
                    queue.push_back((there, distance + 1));
                }
            }
        }
        None
    }

    pub(super) fn report(self, query: Option<Query<'a>>) -> Result<Report> {
        let mut selected = BTreeSet::new();
        let mut visible = BTreeSet::new();
        let scope = if let Some(q) = query {
            visible.insert(q.from);
            visible.extend(q.to);
            // Keep the searches separate. A common neighbour is not a chain of references.
            let mut best: Option<(bool, Vec<&str>)> = None;
            for incoming in [false, true] {
                if matches!(
                    (q.direction, incoming),
                    (Direction::Incoming, false) | (Direction::Outgoing, true)
                ) {
                    continue;
                }
                if let Some(path) = self.search(&q, incoming, &mut selected)
                    && best.as_ref().is_none_or(|(_, old)| path.len() < old.len())
                {
                    best = Some((incoming, path));
                }
            }
            let route = best.map(|(incoming, path)| {
                for pair in path.windows(2) {
                    selected.insert(if incoming {
                        (pair[1], pair[0])
                    } else {
                        (pair[0], pair[1])
                    });
                }
                path.into_iter().map(str::to_owned).collect()
            });
            for &(source, target) in &selected {
                visible.extend([source, target]);
            }
            Some(Scope {
                from: q.from.to_owned(),
                to: q.to.map(str::to_owned),
                direction: q.direction,
                depth: q.depth,
                route,
            })
        } else {
            None
        };
        let included = |p: &str| scope.is_none() || visible.contains(p);
        let isolated = self
            .isolated
            .into_iter()
            .filter(|p| included(p))
            .map(str::to_owned)
            .collect();
        let records = self
            .typed
            .into_iter()
            .filter(|(p, _)| included(p))
            .map(|(p, schema)| Record {
                path: p.to_owned(),
                schema,
            })
            .collect();
        let boundaries: Vec<_> = self
            .boundaries
            .into_iter()
            .filter(|b| included(&b.source))
            .collect();
        let broken = boundaries.iter().filter(|b| b.kind.broken()).count();
        let links: Vec<_> = self
            .fields
            .into_iter()
            .filter(|(pair, _)| scope.is_none() || selected.contains(pair))
            .map(|((source, target), fields)| Link {
                source: source.to_owned(),
                target: target.to_owned(),
                fields: fields.into_iter().collect(),
            })
            .collect();
        let typed_fields = links.iter().map(|link| link.fields.len()).sum();
        Ok(Report {
            scope,
            records,
            links,
            typed_fields,
            boundaries,
            broken,
            isolated,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn charge_repeated_paths_and_every_field_before_keeping_output() {
        let mut budget = Budget {
            fields: 4,
            bytes: 390,
        };
        budget.field(3).unwrap();
        budget.field(3).unwrap();
        assert!(budget.field(1).is_err());
        let mut budget = Budget {
            fields: 1,
            bytes: 100_000,
        };
        budget.field(0).unwrap();
        assert!(budget.field(0).is_err());
    }

    #[test]
    fn do_not_let_an_id_mask_a_local_stem_or_query_filename() {
        let mut graph = Graph::default();
        graph
            .register("library/leave.yaml", Some("library/leave"))
            .unwrap();
        assert!(graph.resolve("library/leave").is_err());
        assert!(graph.register("library/leave.yml", None).is_err());
        assert!(
            graph
                .register("library/new.yaml", Some("library/leave.yaml"))
                .is_err()
        );
    }

    #[test]
    fn depth_is_inclusive_and_tied_routes_prefer_outgoing_then_filename() {
        let mut g = Graph::default();
        for p in ["a", "b", "c", "d", "e"] {
            g.typed.insert(p, "test");
        }
        // Three equal routes. b precedes c and e is incoming.
        for pair in [
            ("a", "c"),
            ("c", "d"),
            ("d", "e"),
            ("e", "a"),
            ("b", "d"),
            ("a", "b"),
        ] {
            g.fields.insert(pair, BTreeSet::from(["owner".into()]));
        }
        let mut query = Query {
            from: "a",
            to: Some("d"),
            depth: 1,
            direction: Direction::Both,
        };
        let mut selected = BTreeSet::new();
        assert!(g.search(&query, false, &mut selected).is_none());
        assert!(g.search(&query, true, &mut selected).is_none());
        query.depth = 2;
        let result = g.report(Some(query)).unwrap();
        result.enforce().unwrap();
        assert_eq!(result.links.len(), 2);
        assert_eq!(result.scope.unwrap().route.unwrap(), ["a", "b", "d"]);
    }
}

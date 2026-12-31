//! Count sheets are local comparison inputs, never applied as inventory adjustments.
use super::{Basis, Snapshot};
use anyhow::{Context, Result, ensure};
use corpospec_types::foundation::{MAX_EXACT, MAX_SCALE, Quantity};
use corpospec_validate::layers::stock::visible_label;
use serde::Deserialize;
use serde_json::Value;
use std::{collections::BTreeMap, fs::File, io::Read, path::Path};

const MAX_SHEET: u64 = 4 * 1024 * 1024;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sheet {
    format_version: u8,
    counted_on: String,
    scope: Coverage,
    entity: String,
    location: String,
    evidence: String,
    lines: Vec<Line>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Coverage {
    Full,
    Sample,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    item: String,
    lot: String,
    quantity: Quantity,
}

type Lots = BTreeMap<String, (String, i128)>;

pub(super) struct Scope<'a> {
    pub entity: Option<&'a str>,
    pub location: Option<&'a str>,
    pub basis: Basis,
    pub counted: BTreeMap<&'a str, Lots>,
}

pub(super) struct Catalog<'a>(BTreeMap<&'a str, (&'static str, &'a Value)>);

impl<'a> Catalog<'a> {
    pub fn build(snapshot: &'a Snapshot) -> Result<Self> {
        let mut names = BTreeMap::new();
        for (file, doc) in snapshot.records() {
            let slug = corpospec_types::root_for_path(file)
                .context("Unknown source record.")?
                .slug;
            let stem = file.rsplit_once('.').context("Missing file extension.")?.0;
            for key in [Some(stem), doc["id"].as_str()].into_iter().flatten() {
                if let Some((_, other)) = names.insert(key, (slug, doc)) {
                    ensure!(
                        std::ptr::eq(other, doc),
                        "Ambiguous stock record identifier."
                    );
                }
            }
        }
        Ok(Self(names))
    }

    fn record(&self, key: &str, expected: &'static str) -> Result<&'a Value> {
        let (slug, value) = self
            .0
            .get(key)
            .with_context(|| format!("Unknown {expected} reference."))?;
        ensure!(*slug == expected, "Expected a {expected} reference.");
        Ok(*value)
    }

    fn id(&self, key: &str, kind: &'static str) -> Result<&'a str> {
        field(self.record(key, kind)?, "id")
    }

    fn owner(&self, doc: &Value) -> Result<&'a str> {
        self.id(field(doc, "entity")?, "entity")
    }

    pub fn scope(&self, entity: Option<&str>, location: Option<&str>) -> Result<Scope<'a>> {
        let mut scope = Scope {
            entity: entity.map(|key| self.id(key, "entity")).transpose()?,
            location: None,
            basis: Basis::Ledger,
            counted: BTreeMap::new(),
        };
        if let Some(key) = location {
            let bin = self.record(key, "location")?;
            self.locate(&mut scope, self.owner(bin)?, key)?;
        }
        Ok(scope)
    }

    fn locate(&self, scope: &mut Scope<'a>, owner: &'a str, key: &str) -> Result<()> {
        let bin = self.record(key, "location")?;
        let location = field(bin, "id")?;
        ensure!(
            owner == self.owner(bin)?
                && scope.entity.is_none_or(|id| id == owner)
                && scope.location.is_none_or(|id| id == location),
            "Count or location belongs to a different owner or bin."
        );
        scope.entity = Some(owner);
        scope.location = Some(location);
        Ok(())
    }

    fn add(&self, scope: &mut Scope<'a>, line: Line, day: &str) -> Result<&'a str> {
        let item = self.record(&line.item, "item-revision")?;
        let id = field(item, "id")?;
        ensure!(
            Some(self.owner(item)?) == scope.entity
                && matches!(field(item, "kind")?, "material" | "good")
                && field(item, "effective_from")? <= day,
            "Count requires a stocked revision for this owner effective by the count date."
        );
        let q = line.quantity;
        ensure!(
            (0..=MAX_EXACT).contains(&q.units)
                && q.scale <= MAX_SCALE
                && visible_label(&q.unit)
                && q.unit == field(item, "unit")?,
            "Count needs a nonnegative exact quantity in the item's unit."
        );
        ensure!(
            visible_label(&line.lot),
            "Supply a visible lot without control characters."
        );
        let nanos = i128::from(q.units) * 10_i128.pow(u32::from(MAX_SCALE - q.scale));
        ensure!(
            scope
                .counted
                .entry(id)
                .or_default()
                .insert(line.lot, (q.unit, nanos))
                .is_none(),
            "Duplicate item and lot in count."
        );
        Ok(id)
    }

    pub fn sheet(&self, scope: &mut Scope<'a>, path: &Path, day: &str) -> Result<()> {
        ensure!(
            path.symlink_metadata()
                .is_ok_and(|m| m.is_file() && m.len() <= MAX_SHEET),
            "Supply a regular stock-count JSON file up to 4 MiB."
        );
        let mut bytes = Vec::new();
        File::open(path)?
            .take(MAX_SHEET + 1)
            .read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_SHEET as usize,
            "Count input exceeds 4 MiB."
        );
        // Decode directly into the typed structure to reject duplicate object keys.
        let sheet: Sheet = serde_json::from_slice(&bytes).map_err(|_| {
            anyhow::anyhow!(
                "Invalid stock-count JSON. Check the required fields, quantities and version."
            )
        })?;
        ensure!(
            sheet.format_version == 1 && sheet.counted_on == day,
            "Use stock-count version 1 for the exact report date."
        );
        ensure!(
            sheet.evidence.chars().any(char::is_alphanumeric) && visible_label(&sheet.evidence),
            "Supply a visible evidence reference for the count."
        );
        ensure!(
            !sheet.lines.is_empty() && sheet.lines.len() <= 50_000,
            "Supply between 1 and 50,000 count lines."
        );
        // Serde also accepts positional arrays for structs. The count format
        // requires named fields at every level, including the nested quantity.
        let shape: Value = serde_json::from_slice(&bytes)?;
        ensure!(
            shape
                .get("lines")
                .and_then(Value::as_array)
                .is_some_and(|rows| rows
                    .iter()
                    .all(|row| row.get("quantity").is_some_and(Value::is_object))),
            "Use JSON objects for the count, its lines and each quantity."
        );
        self.locate(scope, self.id(&sheet.entity, "entity")?, &sheet.location)?;
        scope.basis = match sheet.scope {
            Coverage::Full => Basis::FullCount,
            Coverage::Sample => Basis::Sample,
        };
        for line in sheet.lines {
            self.add(scope, line, day)?;
        }
        Ok(())
    }

    pub fn observation(&self, scope: &mut Scope<'a>, key: &str, day: &str) -> Result<()> {
        let doc = self.record(key, "metric-observation")?;
        let definition = self.record(field(doc, "metric")?, "metric")?;
        ensure!(
            doc["start"] == day
                && doc["end"] == day
                && doc["calculation"].is_null()
                && matches!(
                    field(definition, "unit")?,
                    "units" | "volume" | "area" | "weight" | "count"
                ),
            "Choose a point-in-time quantity observation on the report date."
        );
        let mut dims = BTreeMap::new();
        for dim in doc["dimensions"]
            .as_array()
            .context("Expected item, lot and location dimensions.")?
        {
            ensure!(
                dims.insert(field(dim, "name")?, field(dim, "value")?)
                    .is_none(),
                "Repeated stock dimension."
            );
        }
        ensure!(
            dims.len() == 3
                && ["item", "lot", "location"]
                    .iter()
                    .all(|k| dims.contains_key(k)),
            "A stock sample requires exactly the item, lot and location dimensions."
        );
        self.locate(scope, self.owner(doc)?, dims["location"])?;
        let item = self.add(
            scope,
            Line {
                item: dims["item"].into(),
                lot: dims["lot"].into(),
                quantity: serde_json::from_value(doc["value"].clone())
                    .context("Expected a count quantity.")?,
            },
            day,
        )?;
        let evidence = doc["evidence"]
            .as_array()
            .filter(|a| !a.is_empty())
            .context("A stock observation needs evidence.")?;
        for source in evidence {
            let (kind, record) = self
                .0
                .get(
                    source
                        .as_str()
                        .context("Expected a stock evidence reference.")?,
                )
                .context("Unknown stock evidence.")?;
            match *kind {
                "stock-movement" => {
                    let touches = ["from", "to"]
                        .iter()
                        .filter_map(|k| record[k].as_str())
                        .any(|k| {
                            self.id(k, "location")
                                .is_ok_and(|p| Some(p) == scope.location)
                        });
                    ensure!(
                        touches
                            && field(record, "date")? <= day
                            && record["lot"] == dims["lot"]
                            && self.id(field(record, "item")?, "item-revision")? == item
                            && Some(self.owner(record)?) == scope.entity,
                        "The cited movement must concern this lot, bin and revision by the count date."
                    );
                }
                // The validator checks that the import receipt lists this observation.
                "integration-run" => {}
                _ => anyhow::bail!(
                    "Stock samples need matching stock movements or an import receipt."
                ),
            }
        }
        scope.basis = Basis::Observation;
        Ok(())
    }
}

fn field<'a>(v: &'a Value, key: &str) -> Result<&'a str> {
    v[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .with_context(|| format!("Missing {key} for stock comparison."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn count_keys_and_evidence_must_be_visible_without_format_controls() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
        let snapshot = Snapshot::load(&root.join("forge")).unwrap();
        let catalog = Catalog::build(&snapshot).unwrap();
        let sheet: Value = serde_json::from_slice(
            &std::fs::read(root.join("flows/inventory/dispatch.json")).unwrap(),
        )
        .unwrap();
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("sheet.json");
        for (field, label, ok) in [
            ("/lines/0/lot", "Lot １２", true),
            ("/lines/0/lot", "\u{200b}", false),
            ("/lines/0/lot", "\u{202e}", false),
            ("/evidence", "rack/É-001", true),
            ("/evidence", "rack/\u{202e}001", false),
            ("/evidence", "\u{3164}", false),
        ] {
            let mut input = sheet.clone();
            *input.pointer_mut(field).unwrap() = label.into();
            std::fs::write(&path, input.to_string()).unwrap();
            let mut scope = catalog.scope(None, None).unwrap();
            assert_eq!(
                catalog.sheet(&mut scope, &path, "2026-05-24").is_ok(),
                ok,
                "{field} {label:?}"
            );
        }
    }
}

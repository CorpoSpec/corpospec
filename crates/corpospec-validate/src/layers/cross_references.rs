//! Layer 3: Cross-reference resolution.
//!
//! Every `PathRef`-typed field in a CorpoSpec record is a typed edge in the
//! company graph. Layer 3 walks each parsed YAML file against its generated
//! JSON Schema and, for every property the schema annotates with
//! `x-corpospec-ref` (see [`crate::schemas::SCHEMA_REF_KEYWORD`]), resolves
//! the PathRef value(s) the data carries at that location and verifies two
//! things:
//!
//! 1. **Existence** — the referenced file (or known `id`) exists.
//! 2. **Target type** — the resolved record's schema slug matches one of the
//!    target slugs the property declares.
//!
//! The annotation is the single source of truth for which fields are
//! references and what they may point at. It is generated from the Rust
//! types in `corpospec-types` (BDR: typed cross-entity relationships), so the
//! validator never maintains a hand-curated field list that can drift behind
//! schema growth — the failure mode F005 / F070 documents.
//!
//! ## Conservative skips
//!
//! Layer 3 only hard-fails on a *genuinely-internal* dangling or
//! mis-targeted edge. It deliberately does **not** flag:
//!
//! - **`self`** — an entity's own identity field (`id`); a self-loop carries
//!   no edge.
//! - **`artefact`** — references to opaque files/blobs (PDF, Markdown, signed
//!   documents) that are not CorpoSpec entities. When a property's *only*
//!   declared targets are artefacts, its values are not graph edges and are
//!   skipped. When `artefact` is one of several targets, a value that fails
//!   to resolve as an entity is treated as a (skipped) artefact path rather
//!   than a dangling entity edge.
//! - **cross-repo refs** (`alias:path`) — Layer 3 is single-repo by design.
//!   A ref that names a `connected_repos` alias points outside this tenant's
//!   tree, so it is out of scope here and skipped rather than flagged as a
//!   false-positive dangling ref.
//! - **malformed PathRef shape** is surfaced as its own diagnostic class via
//!   [`validate_path_ref_shape`], symmetrically for single and array refs.

use serde_json::Value;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::refs::{ref_exists_on_disk, validate_path_ref_shape};
use crate::schemas::{
    SCHEMA_REF_ARTEFACT, SCHEMA_REF_KEYWORD, SCHEMA_REF_SELF, all_schemas, schema_for_path,
};

/// Layer 3: Verify all cross-references resolve to existing files and point
/// at a record of the schema-declared target type.
///
/// Returns (error_messages, warning_messages).
pub fn layer3_cross_references(
    parsed: &[(PathBuf, Value)],
    root: &Path,
) -> (Vec<String>, Vec<String>) {
    layer3_with_schemas(parsed, root, &all_schemas())
}

pub(crate) fn layer3_with_schemas(
    parsed: &[(PathBuf, Value)],
    root: &Path,
    schemas: &HashMap<String, Value>,
) -> (Vec<String>, Vec<String>) {
    let mut errors: Vec<String> = Vec::new();

    // Keep the first declaring path for both duplicate diagnostics and
    // target type checks. An id may be an alias for a different file.
    let mut known_ids = HashMap::new();
    // Direct paths also work for records whose id differs from their file name.
    let mut local_paths = HashMap::new();
    for (file, value) in parsed {
        let relative = file.strip_prefix(root).unwrap_or(file);
        local_paths.insert(
            relative
                .with_extension("")
                .to_string_lossy()
                .replace('\\', "/"),
            relative,
        );
        if let Some(id) = value.get("id").and_then(Value::as_str) {
            let path = file.strip_prefix(root).unwrap_or(file);
            match known_ids.entry(id) {
                std::collections::hash_map::Entry::Vacant(slot) => {
                    slot.insert(path);
                }
                std::collections::hash_map::Entry::Occupied(first) => {
                    errors.push(format!(
                        "Layer 3: duplicate id `{id}` declared in both `{}` and `{}` — \
                         every CorpoSpec id must be unique tenant-wide.",
                        first.get().display(),
                        path.display(),
                    ));
                }
            }
        }
    }

    for (file, value) in parsed {
        let relative = file.strip_prefix(root).unwrap_or(file).to_string_lossy();

        // Files with no schema mapping (e.g. journal entries) carry no typed
        // references — there is nothing to resolve. This is more precise than
        // the previous field-name heuristic, which fired on any field named
        // `owner`/`entity`/… regardless of the record type.
        let Some(slug) = schema_for_path(&relative) else {
            continue;
        };
        let Some(schema) = schemas.get(slug) else {
            continue;
        };

        let mut ctx = WalkCtx {
            root,
            known_ids: &known_ids,
            local_paths: &local_paths,
            require_typed_local: corpospec_types::root_by_slug(slug)
                .is_some_and(|s| s.is_operating_record()),
            relative: &relative,
            schema,
            errors: &mut errors,
        };
        ctx.walk(schema, value, "");
    }

    (errors, vec![])
}

/// Shared state for one file's recursive schema-vs-data walk.
struct WalkCtx<'a> {
    root: &'a Path,
    known_ids: &'a HashMap<&'a str, &'a Path>,
    relative: &'a str,
    local_paths: &'a HashMap<String, &'a Path>,
    require_typed_local: bool,
    /// The file's root schema — the resolution scope for `#/$defs/*` `$ref`s.
    schema: &'a Value,
    errors: &'a mut Vec<String>,
}

impl WalkCtx<'_> {
    /// Resolve a local `#/$defs/Name` `$ref` against the file's root schema.
    /// Returns `None` for external `$ref`s (e.g. another schema's `$id`), which
    /// the walk does not follow — those are leaf scalar formats, not nested
    /// reference-bearing structures.
    fn resolve_ref<'s>(&self, schema_node: &'s Value, root_schema: &'s Value) -> Option<&'s Value> {
        let r = schema_node.get("$ref")?.as_str()?;
        let name = r.strip_prefix("#/$defs/")?;
        root_schema.get("$defs")?.get(name)
    }

    /// Walk a schema node against the data value at the same position.
    ///
    /// `path` is the dotted data path (for diagnostics). The walk descends
    /// through `properties`, `items`, `additionalProperties`, and
    /// `anyOf`/`oneOf`/`allOf` branches, following local `$ref`s into
    /// `$defs`. Whenever a *property* schema carries `x-corpospec-ref`, its
    /// data value(s) are resolved as PathRefs and the descent stops there
    /// (PathRefs are leaf strings).
    fn walk(&mut self, schema_node: &Value, data: &Value, path: &str) {
        let Value::Object(node) = schema_node else {
            return;
        };

        // Follow a local $ref to its $defs target before inspecting shape.
        if node.contains_key("$ref") {
            let root_schema = self.schema;
            if let Some(target) = self.resolve_ref(schema_node, root_schema) {
                self.walk(target, data, path);
            }
            return;
        }

        // Object: descend into each declared property present in the data.
        if let Some(props) = node.get("properties").and_then(Value::as_object) {
            let Value::Object(data_map) = data else {
                return;
            };
            for (name, prop_schema) in props {
                let Some(child) = data_map.get(name) else {
                    continue;
                };
                let child_path = if path.is_empty() {
                    name.clone()
                } else {
                    format!("{path}.{name}")
                };

                // A property annotated with x-corpospec-ref is a reference
                // edge: its values are leaf PathRefs, resolved here. Do not
                // recurse into the (string/array-of-string) data.
                if let Some(targets) = ref_targets(prop_schema) {
                    self.resolve_ref_field(&child_path, child, &targets);
                    continue;
                }

                self.walk(prop_schema, child, &child_path);
            }
            return;
        }

        // Array: descend into each element against the item schema.
        if let Some(items) = node.get("items") {
            if let Value::Array(arr) = data {
                for (i, elem) in arr.iter().enumerate() {
                    self.walk(items, elem, &format!("{path}[{i}]"));
                }
            }
            return;
        }

        // Map: descend into each value against the additionalProperties schema.
        if let Some(extra) = node.get("additionalProperties")
            && extra.is_object()
            && let Value::Object(data_map) = data
        {
            for (k, v) in data_map {
                self.walk(extra, v, &format!("{path}.{k}"));
            }
        }

        // Branch nodes: an Option<T> is `anyOf:[{$ref:T},{type:null}]`; a
        // tagged union is `oneOf:[…]`. Descend into every branch — only the
        // structurally-matching one will find data to walk.
        for key in ["anyOf", "oneOf", "allOf"] {
            if let Some(Value::Array(branches)) = node.get(key) {
                for branch in branches {
                    self.walk(branch, data, path);
                }
            }
        }
    }

    /// Resolve a reference field's data value(s) against its declared targets.
    fn resolve_ref_field(&mut self, path: &str, data: &Value, targets: &[String]) {
        match data {
            Value::String(s) => self.check_ref(path, s, targets),
            Value::Array(arr) => {
                for (i, item) in arr.iter().enumerate() {
                    if let Some(s) = item.as_str() {
                        self.check_ref(&format!("{path}[{i}]"), s, targets);
                    }
                }
            }
            // null (an unset Option<PathRef>) or any other shape: nothing to
            // resolve.
            _ => {}
        }
    }

    /// Verify a single PathRef value: shape, existence, and target slug.
    fn check_ref(&mut self, path: &str, ref_value: &str, targets: &[String]) {
        // `self` targets are identity fields — a self-loop is not a graph edge.
        if targets.iter().all(|t| t == SCHEMA_REF_SELF) {
            return;
        }
        // Properties whose *only* target is an opaque artefact carry file
        // paths, not entity edges — out of scope for cross-reference
        // resolution.
        if targets.iter().all(|t| t == SCHEMA_REF_ARTEFACT) {
            return;
        }
        // Malformed shape is its own diagnostic class — surfaced before the
        // existence check so a typo'd path is not also reported as unresolved.
        if let Err(shape_err) = validate_path_ref_shape(ref_value) {
            self.errors.push(format!(
                "Layer 3: {}.{} '{}' is not a valid PathRef ({}).",
                self.relative, path, ref_value, shape_err
            ));
            return;
        }

        // Local controls can only be evaluated against parsed, registered
        // records. Neither a directory, alias, shadowed path nor a company
        // extension can substitute for the declared target type. Markdown
        // decisions are validated separately in Layer 5.
        if self.require_typed_local {
            let by_id = self.known_ids.get(ref_value);
            let by_path = self.local_paths.get(ref_value);
            let target = by_id
                .or(by_path)
                .and_then(|p| schema_for_path(&p.to_string_lossy().replace('\\', "/")));
            let decision = by_id.is_none()
                && by_path.is_none()
                && !is_cross_repo_ref(ref_value)
                && targets.iter().any(|t| t == "bdr")
                && schema_for_path(&format!("{ref_value}.md")) == Some("bdr")
                && self.root.join(format!("{ref_value}.md")).is_file();
            if !decision
                && (is_cross_repo_ref(ref_value)
                    || by_id.zip(by_path).is_some_and(|(a, b)| a != b)
                    || !target.is_some_and(|slug| targets.iter().any(|t| t == slug)))
            {
                self.errors.push(format!(
                    "Layer 3: {}.{} requires an unambiguous local record of type {:?}.",
                    self.relative, path, targets
                ));
            }
            return;
        }

        // The shape check includes cross-repo aliases, but their targets
        // live outside this repository.
        if is_cross_repo_ref(ref_value) {
            return;
        }

        let declared = self.known_ids.get(ref_value);
        if declared.is_none() && !ref_exists_on_disk(ref_value, self.root) {
            // If `artefact` is one of several declared targets, an
            // unresolved value is a plausible artefact path rather than a
            // dangling entity edge — skip conservatively.
            if targets.iter().any(|t| t == SCHEMA_REF_ARTEFACT) {
                return;
            }
            self.errors.push(format!(
                "Layer 3: {}.{} references '{}' which does not exist.",
                self.relative, path, ref_value
            ));
            return;
        }

        // A known id takes precedence over a path. Unmapped locations have
        // no type information, so only check the slug when it is available.
        let resolved = match declared {
            Some(file) => schema_for_path(&file.to_string_lossy()),
            None => schema_for_path(ref_value),
        };
        if let Some(resolved_slug) = resolved {
            let entity_targets = targets
                .iter()
                .any(|t| t != SCHEMA_REF_SELF && t != SCHEMA_REF_ARTEFACT);
            if entity_targets && !targets.iter().any(|t| t == resolved_slug) {
                self.errors.push(format!(
                    "Layer 3: {}.{} references '{}' (a `{}` record) but the schema \
                     declares target {:?}.",
                    self.relative, path, ref_value, resolved_slug, targets
                ));
            }
        }
    }
}

/// Return the `x-corpospec-ref` target slugs for a property schema node, if
/// it carries a non-empty declaration. The keyword sits as a sibling on the
/// property regardless of cardinality (single, optional, or array).
fn ref_targets(prop_schema: &Value) -> Option<Vec<String>> {
    let arr = prop_schema.get(SCHEMA_REF_KEYWORD)?.as_array()?;
    if arr.is_empty() {
        return None;
    }
    let targets: Vec<String> = arr
        .iter()
        .filter_map(|v| v.as_str().map(str::to_string))
        .collect();
    if targets.is_empty() {
        None
    } else {
        Some(targets)
    }
}

/// A cross-repo PathRef carries an `alias:` prefix (`other:entity/company`).
/// The alias segment precedes the first `/` and is separated by `:`.
fn is_cross_repo_ref(ref_value: &str) -> bool {
    match (ref_value.find(':'), ref_value.find('/')) {
        (Some(colon), Some(slash)) => colon < slash,
        (Some(_), None) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::TempDir;

    /// Place a YAML file at `<root>/<rel>` (creating parent dirs) and return
    /// the absolute path. Layer 3 resolves the file's schema slug from its
    /// relative path, so the on-disk location matters.
    fn write_data(root: &Path, rel: &str, body: &str) -> PathBuf {
        let path = root.join(rel);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, body).unwrap();
        path
    }

    fn parse(path: PathBuf, body: &str) -> (PathBuf, Value) {
        (path, serde_yaml::from_str(body).unwrap())
    }

    #[test]
    fn valid_single_ref_passes() {
        // entity.founders -> [person]; people/team/member exists as a person.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_data(root, "people/team/member.yaml", "id: people/team/member");

        let entity = parse(
            root.join("entity/company.yaml"),
            "id: entity/sample-entity\ntype: corporation\nfounders:\n  - people/team/member",
        );
        write_data(
            root,
            "entity/company.yaml",
            "id: entity/sample-entity\ntype: corporation\nfounders:\n  - people/team/member",
        );

        let (errors, _) = layer3_cross_references(&[entity], root);
        assert!(errors.is_empty(), "unexpected: {errors:?}");
    }

    #[test]
    fn missing_target_ref_fails() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "id: entity/sample-entity\ntype: corporation\nfounders:\n  - people/team/ghost";
        write_data(root, "entity/company.yaml", body);
        let entity = parse(root.join("entity/company.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity], root);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("people/team/ghost"));
        assert!(errors[0].contains("does not exist"));
    }

    #[test]
    fn slug_mismatch_fails() {
        // shareholder.holdings[].share_class declares target [stock-class].
        // Pointing it at a `person` record must flag a target mismatch even
        // though the person record exists.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_data(root, "people/team/member.yaml", "id: people/team/member");

        let body = "id: entity/shareholders/x\n\
            entity: people/team/member\n\
            party: people/team/member\n\
            kind: holding_company\n\
            status: active\n\
            holdings:\n  - share_class: people/team/member\n";
        write_data(root, "entity/shareholders/x.yaml", body);
        let sh = parse(root.join("entity/shareholders/x.yaml"), body);

        let (errors, _) = layer3_cross_references(&[sh], root);
        // `entity` declares [entity], `party` declares [entity, person]
        // (person matches), `holdings[].share_class` declares [stock-class].
        // So `entity` and `share_class` mismatch (person != entity/stock-class).
        assert!(
            errors.iter().any(|e| e.contains("share_class")
                && e.contains("a `person` record")
                && e.contains("stock-class")),
            "expected share_class slug mismatch, got: {errors:?}"
        );
    }

    #[test]
    fn self_target_is_skipped() {
        // The `id` field declares target [self]; it must never be resolved as
        // an edge even though it always points at the record's own location.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "id: entity/sample-entity\ntype: corporation";
        write_data(root, "entity/company.yaml", body);
        let entity = parse(root.join("entity/company.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity], root);
        assert!(errors.is_empty(), "self ref should be skipped: {errors:?}");
    }

    #[test]
    fn artefact_only_target_is_skipped() {
        // policy-doc.artefact_ref declares target [artefact]: a .md path that
        // is not a CorpoSpec entity. A non-resolving value must NOT flag.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "id: legal/policy-docs/x\n\
            entity: entity/sample-entity\n\
            policy_kind: retention\n\
            name: P\n\
            version: 1.0.0\n\
            policy_status: published\n\
            audience: workforce\n\
            artefact_ref: legal/policies/x.md\n";
        write_data(root, "legal/policy-docs/x.yaml", body);
        // Make `entity` resolve so only artefact_ref is interesting.
        write_data(
            root,
            "entity/company.yaml",
            "id: entity/sample-entity\ntype: corporation",
        );
        let pd = parse(root.join("legal/policy-docs/x.yaml"), body);
        let entity = parse(
            root.join("entity/company.yaml"),
            "id: entity/sample-entity\ntype: corporation",
        );

        let (errors, _) = layer3_cross_references(&[pd, entity], root);
        assert!(
            !errors.iter().any(|e| e.contains("artefact_ref")),
            "artefact target must be skipped: {errors:?}"
        );
    }

    #[test]
    fn alias_uses_the_declaring_files_schema_for_target_checks() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let parsed = [
            parse(
                root.join("entity/company.yaml"),
                "id: entity/company\nfounders: [staff/member, people/team/lead]",
            ),
            parse(root.join("people/team/member.yaml"), "id: staff/member"),
            parse(root.join("people/roles/lead.yaml"), "id: people/team/lead"),
        ];
        let (errors, _) = layer3_cross_references(&parsed, root);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("people/team/lead"));
        assert!(errors[0].contains("a `role` record"));
    }

    #[test]
    fn cross_repo_ref_is_still_checked_for_valid_shape() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let entity = parse(
            root.join("entity/company.yaml"),
            "founders: [other:people/team/Member]",
        );
        let (errors, _) = layer3_cross_references(&[entity], root);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("not a valid PathRef"));
    }

    #[test]
    fn cross_repo_ref_is_skipped() {
        // An alias:path ref resolves against a connected-repo cache Layer 3
        // does not receive; it must be treated as out-of-scope, not dangling.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "id: entity/company\ntype: corporation\nfounders:\n  - other:people/team/member";
        write_data(root, "entity/company.yaml", body);
        let entity = parse(root.join("entity/company.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity], root);
        assert!(
            errors.is_empty(),
            "cross-repo ref should be skipped: {errors:?}"
        );
    }

    #[test]
    fn array_ref_shape_is_validated() {
        // F069: array refs get the same shape validation as single refs.
        // An uppercase segment is a malformed PathRef shape.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "id: entity/company\ntype: corporation\nfounders:\n  - people/team/Member";
        write_data(root, "entity/company.yaml", body);
        let entity = parse(root.join("entity/company.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity], root);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("not a valid PathRef"));
    }

    #[test]
    fn nested_def_ref_is_resolved() {
        // cap-table.stakeholder_positions[].stakeholder lives inside a $defs
        // struct (StakeholderPosition) reached via items -> $ref. The walk
        // must follow the $ref into $defs and resolve the nested ref.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "id: entity/equity/cap-tables/x\n\
            entity: entity/sample-entity\n\
            as_of: '2026-05-31'\n\
            classes: []\n\
            total_basic: 0\n\
            total_fd: 0.0\n\
            stakeholder_positions:\n\
            \x20 - stakeholder: entity/equity/stakeholders/ghost\n\
            \x20\x20\x20 stock_class: entity/equity/stock-classes/ghost\n\
            \x20\x20\x20 shares_basic: 0\n\
            \x20\x20\x20 shares_fd: 0.0\n\
            \x20\x20\x20 pct_basic: 0.0\n\
            \x20\x20\x20 pct_fd: 0.0\n\
            content_hash: x\n\
            generated_at: '2026-05-31'\n";
        write_data(root, "entity/equity/cap-tables/x.yaml", body);
        let ct = parse(root.join("entity/equity/cap-tables/x.yaml"), body);

        let (errors, _) = layer3_cross_references(&[ct], root);
        // Both nested refs dangle; the walk must have descended into the def.
        assert!(
            errors
                .iter()
                .any(|e| e.contains("stakeholder_positions[0].stakeholder")),
            "nested ref not resolved: {errors:?}"
        );
        assert!(
            errors
                .iter()
                .any(|e| e.contains("stakeholder_positions[0].stock_class")),
            "nested ref not resolved: {errors:?}"
        );
    }

    #[test]
    fn unmapped_file_is_skipped() {
        // A journal entry has no schema mapping; no refs are resolved.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let body = "title: a thought\nbody: people/team/ghost is interesting";
        write_data(root, "journal/2026-01-01.yaml", body);
        let j = parse(root.join("journal/2026-01-01.yaml"), body);

        let (errors, _) = layer3_cross_references(&[j], root);
        assert!(
            errors.is_empty(),
            "unmapped file must be skipped: {errors:?}"
        );
    }

    #[test]
    fn duplicate_id_is_an_error() {
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let a = parse(root.join("a.yaml"), "id: shared/id");
        let b = parse(root.join("b.yaml"), "id: shared/id");

        let (errors, _) = layer3_cross_references(&[a, b], root);
        assert!(
            errors.iter().any(|e| e.contains("duplicate id")),
            "{errors:?}"
        );
    }

    #[test]
    fn ref_resolved_by_known_id_passes() {
        // The entity record declares id `entity/sample-entity` via its own
        // file; another record referencing that id resolves via known_ids
        // even though `entity/sample-entity.yaml` does not exist on disk.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        let entity_body = "id: entity/sample-entity\ntype: corporation";
        write_data(root, "entity/company.yaml", entity_body);
        let entity = parse(root.join("entity/company.yaml"), entity_body);

        // A shareholder pointing entity -> entity/sample-entity.
        let sh_body = "id: entity/shareholders/x\n\
            entity: entity/sample-entity\n\
            party: entity/sample-entity\n\
            kind: holding_company\n\
            status: active\n\
            holdings: []\n";
        write_data(root, "entity/shareholders/x.yaml", sh_body);
        let sh = parse(root.join("entity/shareholders/x.yaml"), sh_body);

        let (errors, _) = layer3_cross_references(&[entity, sh], root);
        assert!(errors.is_empty(), "known-id ref should pass: {errors:?}");
    }

    #[test]
    fn empty_parsed_list_passes() {
        let dir = TempDir::new().unwrap();
        let (errors, _) = layer3_cross_references(&[], dir.path());
        assert!(errors.is_empty());
    }

    #[test]
    fn is_cross_repo_ref_classifies() {
        assert!(is_cross_repo_ref("other:entity/company"));
        assert!(is_cross_repo_ref("sample:people/team/editor"));
        assert!(!is_cross_repo_ref("entity/company"));
        assert!(!is_cross_repo_ref("people/team/member"));
    }

    #[test]
    fn null_optional_ref_is_skipped() {
        // shareholder.ubo_ref is Option<PathRef> (anyOf:[PathRef, null]). A
        // null value carries no edge and must not be resolved.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_data(
            root,
            "entity/company.yaml",
            "id: entity/sample-entity\ntype: corporation",
        );
        let entity = parse(
            root.join("entity/company.yaml"),
            "id: entity/sample-entity\ntype: corporation",
        );
        let body = "id: entity/shareholders/x\n\
            entity: entity/sample-entity\n\
            party: entity/sample-entity\n\
            kind: holding_company\n\
            status: active\n\
            holdings: []\n\
            ubo_ref: null\n";
        write_data(root, "entity/shareholders/x.yaml", body);
        let sh = parse(root.join("entity/shareholders/x.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity, sh], root);
        assert!(errors.is_empty(), "null optional ref must skip: {errors:?}");
    }

    #[test]
    fn optional_ref_with_value_is_resolved() {
        // The same Option<PathRef> field, when populated with a dangling
        // value, must surface — proving anyOf branches are walked.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_data(
            root,
            "entity/company.yaml",
            "id: entity/sample-entity\ntype: corporation",
        );
        let entity = parse(
            root.join("entity/company.yaml"),
            "id: entity/sample-entity\ntype: corporation",
        );
        let body = "id: entity/shareholders/x\n\
            entity: entity/sample-entity\n\
            party: entity/sample-entity\n\
            kind: holding_company\n\
            status: active\n\
            holdings: []\n\
            ubo_ref: entity/ubo/ghost\n";
        write_data(root, "entity/shareholders/x.yaml", body);
        let sh = parse(root.join("entity/shareholders/x.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity, sh], root);
        assert!(
            errors.iter().any(|e| e.contains("ubo_ref")
                && e.contains("entity/ubo/ghost")
                && e.contains("does not exist")),
            "populated optional ref must resolve: {errors:?}"
        );
    }

    #[test]
    fn polymorphic_target_accepts_either_slug() {
        // shareholder.party declares target [entity, person]. Pointing it at
        // a person record (one of the two) must pass; pointing the
        // entity-only `entity` field at the same person must fail.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_data(root, "people/team/member.yaml", "id: people/team/member");
        write_data(
            root,
            "entity/company.yaml",
            "id: entity/sample-entity\ntype: corporation",
        );
        let entity = parse(
            root.join("entity/company.yaml"),
            "id: entity/sample-entity\ntype: corporation",
        );
        let body = "id: entity/shareholders/x\n\
            entity: entity/sample-entity\n\
            party: people/team/member\n\
            kind: holding_company\n\
            status: active\n\
            holdings: []\n";
        write_data(root, "entity/shareholders/x.yaml", body);
        let sh = parse(root.join("entity/shareholders/x.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity, sh], root);
        assert!(
            !errors.iter().any(|e| e.contains(".party")),
            "polymorphic [entity, person] target must accept a person: {errors:?}"
        );
    }

    #[test]
    fn artefact_among_targets_skips_unresolved() {
        // compliance-obligation.evidence_refs declares [audit-evidence,
        // artefact]. A value that does not resolve as an entity is treated as
        // an artefact path and skipped — never a dangling entity edge.
        let dir = TempDir::new().unwrap();
        let root = dir.path();
        write_data(root, "people/team/member.yaml", "id: people/team/member");
        write_data(
            root,
            "entity/company.yaml",
            "id: entity/sample-entity\ntype: corporation",
        );
        let entity = parse(
            root.join("entity/company.yaml"),
            "id: entity/sample-entity\ntype: corporation",
        );
        let body = "id: legal/obligations/x\n\
            entity: entity/sample-entity\n\
            regime: ai_act\n\
            jurisdiction: DE\n\
            title: T\n\
            citation: C\n\
            description: D\n\
            cadence: annual\n\
            owner: people/team/member\n\
            next_due: '2027-01-01'\n\
            status: in_remediation\n\
            evidence_refs:\n  - legal/policies/some-report\n";
        write_data(root, "legal/obligations/x.yaml", body);
        let ob = parse(root.join("legal/obligations/x.yaml"), body);

        let (errors, _) = layer3_cross_references(&[entity, ob], root);
        assert!(
            !errors.iter().any(|e| e.contains("evidence_refs")),
            "artefact-among-targets unresolved value must skip: {errors:?}"
        );
    }
}

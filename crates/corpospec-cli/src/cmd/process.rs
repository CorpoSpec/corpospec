use std::fs::{File, symlink_metadata};
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use corpospec_bridge::process::{
    Enabled, Event, History, ReplayV3, State, replay, replay_v2, replay_v3,
};
use corpospec_types::common::{PathRef, Semver};
use corpospec_types::process_map::ProcessMap;
use corpospec_validate::{layers::layer2_schema_validation, schemas::all_schemas};
use serde::{Deserialize, Deserializer};
use serde_json::{Value, json};

use crate::cmd::yaml::Budget;
use crate::output::{self, OutputFormat};

const MAX_BYTES: u64 = 1024 * 1024;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Log {
    version: u8,
    process: PathRef,
    revision: Semver,
    events: Vec<Observation>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Observation {
    node: String,
    role: PathRef,
    evidence: PathRef,
    #[serde(default, deserialize_with = "present_flow")]
    flow: Option<String>,
}

// An omitted flow is valid on a task. An explicit null is never a flow ID.
fn present_flow<'de, D: Deserializer<'de>>(input: D) -> Result<Option<String>, D::Error> {
    String::deserialize(input).map(Some)
}

fn read(path: &Path) -> Result<Vec<u8>> {
    ensure!(
        symlink_metadata(path).is_ok_and(|m| m.is_file()),
        "Supply a regular file."
    );
    let mut bytes = Vec::new();
    let size = File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| anyhow!("Cannot read input."))?;
    ensure!(u64::try_from(size)? <= MAX_BYTES, "The file exceeds 1 MiB.");
    Ok(bytes)
}

fn read_map(path: &Path) -> Result<ProcessMap> {
    let value = Budget::default().parse(&read(path)?)?;
    // The published document schema permits extensions inside nodes and
    // flows. Replay cannot safely ignore an unknown control or condition.
    let mut schemas = all_schemas();
    schemas.retain(|slug, _| slug == "process-map");
    let schema = schemas
        .get_mut("process-map")
        .context("Missing process map schema.")?;
    for name in ["BpmnNode", "ProcessFlow", "SwimLane"] {
        let object = schema["$defs"]
            .get_mut(name)
            .context("Missing process definition.")?;
        object["additionalProperties"] = Value::Bool(false);
    }
    let inputs = [("operations/processes/map.yaml".into(), value)];
    let (errors, _) = layer2_schema_validation(&inputs, &schemas, Path::new(""));
    ensure!(
        errors.is_empty(),
        "Check the process map schema and remove unknown fields."
    );
    let [(_, value)] = inputs;
    serde_json::from_value(value).map_err(|_| anyhow!("Invalid process map."))
}

fn read_log(path: &Path) -> Result<Log> {
    let bytes = read(path)?;
    // Serde also accepts positional arrays for structs. Require keyed records
    // and deserialize the original bytes so duplicate keys remain visible.
    let shape: Value = serde_json::from_slice(&bytes).map_err(|_| anyhow!("Expected JSON."))?;
    ensure!(
        shape
            .get("events")
            .and_then(Value::as_array)
            .is_some_and(|events| events.iter().all(Value::is_object)),
        "Supply a JSON object with an events array of objects."
    );
    serde_json::from_slice(&bytes)
        .map_err(|_| anyhow!("Check history fields, types and duplicate keys."))
}

fn evaluate<'a>(map: &'a ProcessMap, log: &'a Log) -> Result<ReplayV3<'a>> {
    let history = History {
        version: log.version,
        process: &log.process,
        revision: &log.revision,
        events: log
            .events
            .iter()
            .map(|event| Event {
                node: &event.node,
                role: &event.role,
                evidence: &event.evidence,
                flow: event.flow.as_deref(),
            })
            .collect(),
    };
    if log.version == 3 {
        return replay_v3(map, &history).map_err(Into::into);
    }
    let (trace, next, end) = if log.version == 2 {
        let result = replay_v2(map, &history)?;
        (result.trace, result.next, result.end)
    } else {
        let result = replay(map, &history)?;
        let (next, end) = match result.state {
            State::Pending { node, role, flows } => (vec![Enabled { node, role, flows }], None),
            State::Complete { end } => (vec![], Some(end)),
        };
        (result.trace, next, end)
    };
    Ok(ReplayV3 {
        trace,
        next,
        end,
        rework: vec![],
    })
}

/// Read the process, revision, entity and last recorded evidence from the
/// same replay. This checks references and ordering, never actor identity.
#[cfg(any(unix, test))]
pub(super) fn verified_end(
    map: &Path,
    events: &Path,
    required: &str,
) -> Result<(String, String, String, String)> {
    let map = read_map(map).context("Cannot load the process map.")?;
    let log = read_log(events).context("Cannot load the event history.")?;
    let result = evaluate(&map, &log)?;
    ensure!(
        result.end == Some(required),
        "The process did not reach the required terminal node."
    );
    let evidence = result
        .trace
        .last()
        .context("Missing terminal evidence.")?
        .evidence
        .0
        .clone();
    Ok((map.id.0, map.version.0, map.entity.0, evidence))
}

pub fn run(
    map: &Path,
    events: &Path,
    require_complete: bool,
    require_end: Option<&str>,
    format: OutputFormat,
) -> Result<()> {
    let map = read_map(map).context("Cannot load the process map.")?;
    let log = read_log(events).context("Cannot load the event history.")?;
    let result = evaluate(&map, &log)?;
    let status = if result.end.is_some() {
        "complete"
    } else {
        "pending"
    };
    match format {
        OutputFormat::Text => {
            println!("{} v{}  {status}", map.id.0, map.version.0);
            for step in &result.trace {
                println!(
                    "  {}  {}  {}  -> {}",
                    step.node, step.role.0, step.evidence.0, step.flow
                );
            }
            for count in &result.rework {
                println!("Rework  {}  {} of {}", count.flow, count.used, count.limit);
            }
            for Enabled { node, role, flows } in &result.next {
                println!("Next  {node}  {}", role.0);
                if !flows.is_empty() {
                    println!("Flows  {}", flows.join(", "));
                }
            }
            if let Some(id) = result.end {
                println!("End  {id}");
            }
        }
        _ => {
            let trace: Vec<_> = result.trace.iter().map(|step| json!({
                "node": step.node, "role": step.role, "evidence": step.evidence, "flow": step.flow
            })).collect();
            let mut next: Vec<_> = result
                .next
                .iter()
                .map(|step| {
                    json!({
                        "node": step.node, "role": step.role, "flows": step.flows
                    })
                })
                .collect();
            let next = if log.version == 1 {
                next.pop().unwrap_or(Value::Null)
            } else {
                Value::Array(next)
            };
            let mut report = json!({
                "version": log.version, "process": map.id, "revision": map.version,
                "status":status, "trace":trace, "next":next, "end":result.end
            });
            if log.version == 3 {
                report["rework"] = Value::Array(
                    result
                        .rework
                        .iter()
                        .map(|count| {
                            json!({
                                "flow":count.flow,"limit":count.limit,"used":count.used
                            })
                        })
                        .collect(),
                );
            }
            output::render(&report, format)?;
        }
    }
    ensure!(
        !require_complete || result.end.is_some(),
        "The process is pending."
    );
    ensure!(
        require_end.is_none_or(|id| result.end == Some(id)),
        "The process did not reach the required terminal node."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn verifies_terminal_evidence_from_the_same_loaded_snapshot() -> Result<()> {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/flows");
        let map = fixtures.join("parallel-release.yaml");
        let events = fixtures.join("parallel-release.json");
        assert_eq!(
            verified_end(&map, &events, "released")?,
            (
                "operations/processes/parallel-release".into(),
                "1.0.0".into(),
                "entity/store".into(),
                "knowledge/artefacts/review-42".into()
            )
        );
        assert!(verified_end(&map, &events, "held").is_err());
        let mut history: Value = serde_json::from_slice(&fs::read(&events)?)?;
        history["events"] = json!([]);
        let dir = tempfile::tempdir()?;
        let missing = dir.path().join("pending.json");
        fs::write(&missing, history.to_string())?;
        assert!(verified_end(&map, &missing, "released").is_err());

        let guide = include_str!("../../../corpospec-bridge/PROCESS.md");
        let block = |marker| {
            guide
                .split_once(marker)
                .expect("sample")
                .1
                .split_once("```")
                .expect("end of sample")
                .0
        };
        let source = dir.path().join("map.yaml");
        fs::write(&source, block("```yaml"))?;
        fs::write(&missing, block("```json"))?;
        assert_eq!(
            verified_end(&source, &missing, "release")?.0,
            "operations/processes/release"
        );
        assert!(verified_end(&source, &missing, "hold").is_err());
        fs::write(
            &source,
            block("```yaml").replace("entity/sample", "entity/.."),
        )?;
        assert!(verified_end(&source, &missing, "release").is_err());
        Ok(())
    }
}

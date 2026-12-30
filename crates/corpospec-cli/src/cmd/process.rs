use std::fs::{File, symlink_metadata};
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result, anyhow, ensure};
use corpospec_bridge::process::{Event, History, State, replay};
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

pub fn run(
    map: &Path,
    events: &Path,
    require_complete: bool,
    require_end: Option<&str>,
    format: OutputFormat,
) -> Result<()> {
    let map = read_map(map).context("Cannot load the process map.")?;
    let log = read_log(events).context("Cannot load the event history.")?;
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
    let result = replay(&map, &history)?;
    let (status, next, end) = match &result.state {
        State::Pending { node, role, flows } => (
            "pending",
            Some(json!({"node":node,"role":role,"flows":flows})),
            None,
        ),
        State::Complete { end } => ("complete", None, Some(end)),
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
            if let State::Pending { node, role, flows } = &result.state {
                println!("Next  {node}  {}", role.0);
                if !flows.is_empty() {
                    println!("Flows  {}", flows.join(", "));
                }
            } else if let Some(id) = end {
                println!("End  {id}");
            }
        }
        _ => {
            let trace: Vec<_> = result.trace.iter().map(|step| json!({
                "node": step.node, "role": step.role, "evidence": step.evidence, "flow": step.flow
            })).collect();
            output::render(
                &json!({
                    "version": log.version, "process": map.id, "revision": map.version,
                    "status":status, "trace":trace, "next":next, "end":end
                }),
                format,
            )?;
        }
    }
    ensure!(
        !require_complete || end.is_some(),
        "The process is pending."
    );
    ensure!(
        require_end.is_none_or(|id| end.copied() == Some(id)),
        "The process did not reach the required terminal node."
    );
    Ok(())
}

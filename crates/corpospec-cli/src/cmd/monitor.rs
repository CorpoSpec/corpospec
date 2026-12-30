use super::close::{confirmations, exclusive, read, schema, status};
use crate::output::OutputFormat;
use anyhow::{Context, Result, ensure};
use corpospec_ontology::evidence::{
    Bundle, BundleVersion, Expected, Policy,
    monitor::{Checkpoint, Frame, Outcome},
};
use std::{
    fs::{self, File},
    io::{self, BufRead, Read, Write},
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, clap::ValueEnum)]
enum Input {
    Frame,
    Update,
}

#[derive(clap::Args)]
pub struct Args {
    /// Expected events for the full monitoring window
    #[arg(required_unless_present = "schema")]
    expected: Option<PathBuf>,
    /// Separately provisioned policy. Every authority must stay current
    #[arg(long, required_unless_present = "schema")]
    policy: Option<PathBuf>,
    /// Private operator checkpoint file
    #[arg(long, required_unless_present = "schema")]
    state: Option<PathBuf>,
    /// Start a new checkpoint. Never replaces an existing one
    #[arg(long, requires = "state", conflicts_with = "tick")]
    initialize: bool,
    /// One JSON bundle, or - for a continuous stream of newline-delimited bundles
    #[arg(long, required_unless_present_any=["schema","tick"], conflicts_with="tick")]
    update: Option<PathBuf>,
    /// Re-evaluate the current checkpoint without adding observations
    #[arg(long)]
    tick: bool,
    /// Replay date (YYYY-MM-DD). Defaults to the UTC date of each update
    #[arg(long)]
    as_of: Option<String>,
    /// Print a schema for the signed payload or the outer bundle
    #[arg(long, conflicts_with_all=["expected","policy","state","update","tick","as_of","initialize"])]
    schema: Option<Input>,
}

const MAX_STATE: u64 = 64 * 1024 * 1024;
const MAX_LINE: u64 = 16 * 1024 * 1024;

struct Lock(PathBuf);
impl Drop for Lock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

fn acquire(path: &Path) -> Result<Lock> {
    let mut lock = path.as_os_str().to_owned();
    lock.push(".lock");
    let lock = PathBuf::from(lock);
    exclusive(&lock)
        .context("Cannot acquire the checkpoint lock. Check permissions and other writers.")?;
    Ok(Lock(lock))
}

fn restore(path: &Path) -> Result<Checkpoint> {
    ensure!(
        path.symlink_metadata()?.is_file(),
        "Use a regular checkpoint file."
    );
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_STATE + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_STATE,
        "Limit the checkpoint to 64 MiB."
    );
    serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("Invalid checkpoint. Restore the last committed copy."))
}

fn publish(next: &Path, path: &Path, initialize: bool) -> Result<()> {
    if initialize {
        // Input can block indefinitely. Enforce create-only at publication
        // even when another process ignores the cooperative writer lock.
        fs::hard_link(next,path).context("Cannot publish a new checkpoint. Use a fresh path on a filesystem supporting hard links.")?;
        fs::remove_file(next)?;
    } else {
        fs::rename(next, path)?;
    }
    Ok(())
}

fn commit(path: &Path, checkpoint: &Checkpoint, initialize: bool) -> Result<()> {
    let bytes = serde_json::to_vec(checkpoint)?;
    ensure!(
        bytes.len() as u64 <= MAX_STATE,
        "The checkpoint exceeds 64 MiB."
    );
    let mut name = path.as_os_str().to_owned();
    name.push(".next");
    let next = PathBuf::from(name);
    let mut file =
        exclusive(&next).context("Check the checkpoint staging file and directory permissions.")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    publish(&next, path, initialize)?;
    #[cfg(unix)]
    File::open(
        path.parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new(".")),
    )?
    .sync_all()?;
    Ok(())
}

fn emit(result: &Outcome, format: OutputFormat) -> Result<()> {
    let mut out = io::stdout().lock();
    match format {
        OutputFormat::Json => {
            serde_json::to_writer(&mut out, result)?;
            writeln!(out)?;
        }
        OutputFormat::Yaml => {
            writeln!(out, "---")?;
            serde_yaml::to_writer(&mut out, result)?;
        }
        OutputFormat::Text => {
            writeln!(
                out,
                "{}  Through {}   {} future events   Period {}",
                status(result.passed),
                result.through,
                result.remaining,
                if result.complete { "complete" } else { "open" }
            )?;
            for feed in &result.feeds {
                writeln!(
                    out,
                    "  {}   sequence {}   {}{}",
                    feed.source,
                    feed.sequence.unwrap_or_default(),
                    feed.through.as_deref().unwrap_or("no coverage"),
                    if feed.holds.is_empty() {
                        String::new()
                    } else {
                        format!("   {}", feed.holds.join(", "))
                    }
                )?;
            }
            confirmations(&mut out, &result.reconciliation)?;
        }
    }
    out.flush()?;
    Ok(())
}

fn tick() -> Bundle {
    Bundle {
        version: BundleVersion::V1,
        envelopes: vec![],
    }
}

fn stream(live: bool, handle: &mut impl FnMut(Bundle) -> Result<()>) -> Result<()> {
    use std::{
        sync::mpsc::{self, RecvTimeoutError},
        time::Duration,
    };
    // Keep evaluating freshness when the pipe stays open but a producer
    // stalls, including in the middle of a line. Bound read-ahead to one.
    let (tx, rx) = mpsc::sync_channel(0);
    std::thread::Builder::new().spawn(move || {
        let mut stdin = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            match stdin
                .by_ref()
                .take(MAX_LINE + 1)
                .read_until(b'\n', &mut line)
            {
                Ok(0) => {
                    let _ = tx.send(Ok(None));
                    break;
                }
                Ok(_) => {
                    if tx.send(Ok(Some(line))).is_err() {
                        break;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(e));
                    break;
                }
            }
        }
    })?;
    let mut count = 0u64;
    loop {
        let line = match rx.recv_timeout(Duration::from_secs(60)) {
            Err(RecvTimeoutError::Timeout) => {
                if live {
                    handle(tick())?;
                }
                continue;
            }
            Err(RecvTimeoutError::Disconnected) => {
                anyhow::bail!("Feed reader stopped unexpectedly.")
            }
            Ok(result) => match result? {
                Some(line) => line,
                None => break,
            },
        };
        count += 1;
        ensure!(
            line.len() as u64 <= MAX_LINE,
            "Limit each feed update to 16 MiB."
        );
        let bundle: Bundle = serde_json::from_slice(&line)
            .map_err(|_| anyhow::anyhow!("Invalid feed update on line {count}."))?;
        ensure!(
            serde_json::to_value(&bundle)? == serde_json::from_slice::<serde_json::Value>(&line)?,
            "Use object-shaped feed updates."
        );
        handle(bundle).with_context(|| format!("Feed update {count} failed."))?;
    }
    ensure!(count > 0, "The feed ended without an update.");
    Ok(())
}

pub fn run(args: Args, format: OutputFormat) -> Result<()> {
    if let Some(input) = args.schema {
        return match input {
            Input::Frame => schema::<Frame>(format),
            Input::Update => schema::<Bundle>(format),
        };
    }
    let policy = read::<Policy>(&args.policy.context("Supply a policy.")?)?;
    let expected = read::<Expected>(&args.expected.context("Supply expected events.")?)?;
    let path = args.state.context("Supply the checkpoint path.")?;
    let _lock = acquire(&path)?;
    let mut state = if args.initialize {
        ensure!(
            matches!(path.symlink_metadata(),Err(e) if e.kind()==io::ErrorKind::NotFound),
            "Choose a new checkpoint path."
        );
        None
    } else {
        Some(
            restore(&path)
                .context("Cannot load checkpoint. Use --initialize only for a new stream.")?,
        )
    };
    let mut passed = true;
    let mut handle = |bundle: Bundle| -> Result<()> {
        let today = args.as_of.clone().unwrap_or_else(corpospec_bridge::today);
        let (next, result) = policy.monitor(&expected, state.as_ref(), &bundle, &today)?;
        commit(&path, &next, state.is_none())?;
        state = Some(next);
        passed &= result.passed;
        emit(&result, format)
    };
    if let Some(update) = args.update {
        if update == Path::new("-") {
            stream(args.as_of.is_none(), &mut handle)?;
        } else {
            handle(read(&update)?)?;
        }
    } else {
        handle(tick())?;
    }
    ensure!(
        passed,
        "One or more monitoring checks were held. Review the individual results."
    );
    Ok(())
}

#[test]
fn first_publish_does_not_clobber_a_file_created_while_waiting_for_input() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("checkpoint");
    let _lock = acquire(&path).unwrap();
    let staged = dir.path().join("checkpoint.next");
    fs::write(&staged, "new state").unwrap();
    fs::write(&path, "someone else's file").unwrap();
    assert!(publish(&staged, &path, true).is_err());
    assert_eq!(fs::read_to_string(path).unwrap(), "someone else's file");
}

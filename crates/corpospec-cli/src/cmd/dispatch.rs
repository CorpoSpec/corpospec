//! Explicit, operator-controlled handoff. No command, URL or filesystem path
//! can be supplied by a flow or by the process evidence.
use crate::output::OutputFormat;
use anyhow::Result;
use std::path::PathBuf;

#[derive(clap::Args)]
pub struct Args {
    /// Proposed action, as a regular JSON file
    #[arg(required_unless_present_any = ["schema", "provider_schema"])]
    action: Option<PathBuf>,
    /// Trusted operator directory containing grants, adapters and journal
    #[arg(long, required_unless_present_any = ["schema", "provider_schema"])]
    control: Option<PathBuf>,
    /// Print JSON schemas for actions, grants, requests and receipts
    #[arg(long, conflicts_with_all=["action","control","execute","recover"])]
    schema: bool,
    /// Print JSON schemas for minimal HTTPS work and confirmation records
    #[arg(long, conflicts_with_all=["schema","action","control","execute","recover"])]
    provider_schema: bool,
    /// Record the intent and ask the adapter to apply it once
    #[arg(long, conflicts_with = "recover")]
    execute: bool,
    /// Look up an uncertain outcome. Never issue another apply
    #[arg(long)]
    recover: bool,
}

pub fn run(args: Args, format: OutputFormat) -> Result<()> {
    let machine = match format {
        OutputFormat::Yaml => OutputFormat::Yaml,
        _ => OutputFormat::Json,
    };
    if args.schema {
        return crate::output::render(&corpospec_ontology::dispatch::schemas(), machine);
    }
    if args.provider_schema {
        return crate::output::render(&corpospec_ontology::dispatch::provider::schemas(), machine);
    }
    #[cfg(unix)]
    {
        unix::run(args, format)
    }
    #[cfg(not(unix))]
    anyhow::bail!("Dispatch requires a Unix operator directory and local socket.")
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::fs::{File, OpenOptions, symlink_metadata};
    use std::io::{ErrorKind, Read, Write};
    use std::net::Shutdown;
    use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt};
    use std::os::unix::net::UnixStream;
    use std::path::Path;
    use std::sync::mpsc;
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    use crate::{cmd::process::verified_end, output};
    use anyhow::{Context, anyhow, bail, ensure};
    use corpospec_ontology::dispatch::{Action, Grant, Method, Receipt, Request};
    use serde::{Serialize, de::DeserializeOwned};
    use serde_json::{Value, json};

    const MAX: usize = 16 * 1024;
    const TIMEOUT: Duration = Duration::from_secs(5);

    fn now() -> Result<u64> {
        Ok(SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .context("Check the system clock.")?
            .as_secs())
    }

    fn decode<T: DeserializeOwned + Serialize>(bytes: &[u8]) -> Result<T> {
        let value: T = serde_json::from_slice(bytes)
            .map_err(|_| anyhow!("Check action, grant or receipt fields."))?;
        // Serde may also decode positional arrays. Only the canonical object shape is portable.
        ensure!(
            serde_json::to_value(&value)? == serde_json::from_slice::<Value>(bytes)?,
            "Expected keyed JSON records."
        );
        Ok(value)
    }

    fn read<T: DeserializeOwned + Serialize>(path: &Path) -> Result<T> {
        ensure!(
            symlink_metadata(path).is_ok_and(|m| m.is_file()),
            "Expected a regular JSON file."
        );
        let mut bytes = Vec::new();
        File::open(path)?.take(16385).read_to_end(&mut bytes)?;
        ensure!(bytes.len() <= MAX, "Action record exceeds 16 KiB.");
        decode(&bytes)
    }

    fn directory(path: &Path, owner: u32) -> Result<()> {
        ensure!(
            symlink_metadata(path)
                .is_ok_and(|m| m.is_dir() && m.uid() == owner && m.mode() & 0o077 == 0),
            "Use private control directories with one owner."
        );
        Ok(())
    }

    fn protected(path: &Path, owner: u32) -> Result<()> {
        ensure!(
            symlink_metadata(path).is_ok_and(|m| m.is_file()
                && m.uid() == owner
                && m.mode() & 0o022 == 0
                && m.nlink() == 1),
            "Use regular, protected operator files."
        );
        Ok(())
    }

    fn exists(path: &Path) -> Result<bool> {
        match symlink_metadata(path) {
            Ok(_) => Ok(true),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
            Err(_) => bail!("Cannot check the action journal."),
        }
    }

    /// The successful exclusive create owns the only right to send apply.
    /// A crash before both syncs leaves no external effect. A partial record
    /// blocks further dispatch until the operator investigates.
    fn persist(path: &Path, value: &impl Serialize) -> Result<()> {
        let bytes = serde_json::to_vec(value)?;
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(path)
            .context("Cannot claim the journal entry. Check for an existing attempt.")?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        File::open(path.parent().context("Missing journal directory.")?)?.sync_all()?;
        Ok(())
    }

    fn remaining(deadline: Instant) -> Result<Duration> {
        deadline
            .checked_duration_since(Instant::now())
            .filter(|t| !t.is_zero())
            .context("Adapter timed out.")
    }

    fn connect(socket: PathBuf, deadline: Instant) -> Result<UnixStream> {
        // A full Unix socket backlog can block connect. The connector thread
        // never sees the action and cannot send a late request.
        let (send, recv) = mpsc::sync_channel(1);
        std::thread::Builder::new().spawn(move || {
            let _ = send.send(UnixStream::connect(socket));
        })?;
        Ok(recv.recv_timeout(remaining(deadline)?)??)
    }

    fn exchange(mut socket: UnixStream, request: &Request, deadline: Instant) -> Result<Receipt> {
        let bytes = serde_json::to_vec(request)?;
        ensure!(bytes.len() <= MAX, "Adapter request exceeds 16 KiB.");
        request.grant.authorize(&request.grant.action, now()?)?;
        socket.set_write_timeout(Some(remaining(deadline)?))?;
        socket.write_all(&bytes)?;
        socket.shutdown(Shutdown::Write)?;
        let mut reply = Vec::new();
        let mut buf = [0; 1024];
        loop {
            socket.set_read_timeout(Some(remaining(deadline)?))?;
            let n = socket.read(&mut buf)?;
            if n == 0 {
                break;
            }
            ensure!(reply.len() + n <= MAX, "Adapter reply exceeds 16 KiB.");
            reply.extend_from_slice(&buf[..n]);
        }
        let receipt: Receipt = decode(&reply)?;
        receipt.verify(&request.grant.action)?;
        Ok(receipt)
    }

    fn deliver(root: &Path, owner: u32, grant: Grant, recover: bool) -> Result<Receipt> {
        let journal = root.join("journal");
        let action = &grant.action;
        let intent = journal.join(format!("{}.intent.json", action.id));
        let result = journal.join(format!("{}.receipt.json", action.id));
        let claimed = exists(&intent)?;
        if claimed {
            protected(&intent, owner)?;
            ensure!(
                read::<Grant>(&intent)?.action == *action,
                "Action ID already claimed by a different action."
            );
            if exists(&result)? {
                protected(&result, owner)?;
                let receipt: Receipt = read(&result)?;
                receipt.verify(action)?;
                return Ok(receipt);
            }
            ensure!(
                recover,
                "Outcome unknown. Use --recover to look up this ID."
            );
        } else {
            ensure!(
                !recover && !exists(&result)?,
                "Missing corresponding action intent."
            );
        }
        let target = root
            .join("adapters")
            .join(format!("{}.sock", action.adapter));
        ensure!(
            symlink_metadata(&target).is_ok_and(|m| m.file_type().is_socket() && m.uid() == owner),
            "Expected a trusted adapter socket."
        );
        let deadline = Instant::now() + TIMEOUT;
        // Establish transport before claiming. No request is sent until the
        // intent and directory have reached durable storage.
        let socket = connect(target, deadline).context("Cannot connect to the adapter.")?;
        let method = if recover {
            Method::Lookup
        } else {
            grant.authorize(action, now()?)?;
            persist(&intent, &grant)?;
            Method::Apply
        };
        let request = Request { method, grant };
        let receipt = exchange(socket, &request, deadline)
            .context("Unconfirmed outcome. Look up this ID with --recover.")?;
        persist(&result, &receipt)
            .context("Cannot persist receipt. Inspect the journal before recovery.")?;
        Ok(receipt)
    }

    pub fn run(args: Args, format: OutputFormat) -> Result<()> {
        let action: Action = read(&args.action.context("Missing proposed action.")?)?;
        action.validate()?;
        let root: PathBuf = args
            .control
            .context("Missing control directory.")?
            .components()
            .collect();
        let owner = symlink_metadata(&root)
            .context("Missing operator directory.")?
            .uid();
        let grants = root.join("grants");
        let approval = grants.join(&action.id);
        for dir in [
            &root,
            &grants,
            &approval,
            &root.join("journal"),
            &root.join("adapters"),
        ] {
            directory(dir, owner)?;
        }
        let grant_file = approval.join("grant.json");
        let map = approval.join("map.yaml");
        let history = approval.join("history.json");
        for file in [&grant_file, &map, &history] {
            protected(file, owner)?;
        }
        let grant: Grant = read(&grant_file)?;
        grant.authorize(&action, now()?)?;
        let (process, revision, entity, evidence) = verified_end(&map, &history, &action.end)?;
        ensure!(
            process == action.process
                && revision == action.revision
                && entity == action.entity
                && evidence == action.evidence,
            "The approved process, entity or terminal evidence differs from the request."
        );
        if let Some(settlement) = &action.settlement {
            let group_file = approval.join("group.json");
            let ledger_file = approval.join("ledger.json");
            protected(&group_file, owner)?;
            protected(&ledger_file, owner)?;
            let group = crate::cmd::group::load(&group_file)?;
            use crate::cmd::reconcile::{Statement, read_ledger};
            match read_ledger(&ledger_file)? {
                Statement::Single(l) => settlement.verify(&action.entity, &group, &l),
                Statement::Portfolio(p) => settlement.verify_portfolio(&action.entity, &group, &p),
            }
            .context("The required settlement did not reconcile.")?;
        }
        let receipt = if args.execute || args.recover {
            Some(deliver(&root, owner, grant, args.recover)?)
        } else {
            None
        };
        let status = if receipt.is_some() {
            "applied"
        } else {
            "verified"
        };
        let reference = receipt.as_ref().map(|r| &r.reference);
        match format {
            OutputFormat::Text => println!(
                "{}  {}  {}  {}",
                action.id,
                action.entity,
                status,
                reference.map_or("", String::as_str)
            ),
            _ => output::render(
                &json!({"action":action,"status":status,"reference":reference}),
                format,
            )?,
        }
        Ok(())
    }
}

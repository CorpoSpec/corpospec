use super::{Basis, Finding, Report, Status};
use anyhow::{Context, Result};
use std::{fmt::Write as _, io::Write as _, path::Path};

fn unsafe_char(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{206f}')
}

fn clean(s: &str) -> String {
    s.replace(unsafe_char, "�")
}

fn amount(value: Option<&str>, unit: &str, signed: bool) -> String {
    let Some(value) = value else {
        return "—".into();
    };
    // Keep the canonical decimal string. Even a very small discrepancy matters.
    let plus =
        signed && !value.starts_with(['-', '+']) && value.bytes().any(|b| matches!(b, b'1'..=b'9'));
    let unit = if unit == "piece" && !matches!(value, "1" | "-1") {
        "pieces"
    } else {
        unit
    };
    format!("{}{} {unit}", if plus { "+" } else { "" }, clean(value))
}

impl Report {
    pub fn text(&self) -> String {
        let basis = match self.basis {
            Basis::Ledger => "Movement ledger",
            Basis::FullCount => "Full count",
            Basis::Sample => "Sample count",
            Basis::Observation => "Stock observation",
        };
        let status = match self.status {
            Status::NoActivity => "No activity",
            Status::BookOnly => "Book only",
            Status::Matched => "Full count matched",
            Status::SampleMatched => "Sample matched",
            Status::Differences => "Differences found",
        };
        let mut out = format!(
            "Stock reconciliation · end of day {}\n{basis} · {status} · {} {}\nOwner {} · Location {}\n",
            clean(&self.as_of),
            self.positions.len(),
            if self.positions.len() == 1 {
                "position"
            } else {
                "positions"
            },
            clean(self.entity.as_deref().unwrap_or("all")),
            clean(self.location.as_deref().unwrap_or("all")),
        );
        for p in &self.positions {
            let finding = match p.finding {
                Finding::Unchecked => "Unchecked",
                Finding::Matched => "Matched",
                Finding::Missing => "Count missing",
                Finding::Unexpected => "Unexpected count",
                Finding::Difference => "Difference",
            };
            let unit = clean(&p.unit);
            writeln!(
                out,
                "\n[{finding}] {} · Lot {}\n  {} · {}\n  Book {}   Counted {}   Difference {}",
                clean(&p.item),
                clean(&p.lot),
                clean(&p.entity),
                clean(&p.location),
                amount(p.book.as_deref(), &unit, false),
                amount(p.counted.as_deref(), &unit, false),
                amount(p.difference.as_deref(), &unit, true),
            )
            .unwrap();
            if p.movements.is_empty() {
                out.push_str("  No recorded movements for this position.\n");
            }
            for m in &p.movements {
                writeln!(
                    out,
                    "  {} #{}  {}  {}  →  {}  [{}]",
                    clean(&m.date),
                    m.sequence,
                    clean(&m.kind),
                    amount(Some(&m.delta), &unit, true),
                    amount(Some(&m.balance), &unit, false),
                    clean(&m.id),
                )
                .unwrap();
            }
        }
        out.push_str("\nDifference = counted minus book. A dash means unavailable. An arrow shows the balance after a recorded movement.\n");
        out
    }

    pub fn write_html(&self, path: &Path) -> Result<()> {
        let parent = path
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        let mut output = tempfile::NamedTempFile::new_in(parent)?;
        let mut file = std::io::BufWriter::new(&mut output);
        let (start, end) = include_str!("explorer.html")
            .split_once("<!--DATA-->")
            .context("Missing stock report template marker.")?;
        // Embed the computed report only. Preserve its exact JSON values while
        // preventing script termination and invisible direction changes in source.
        let json = serde_json::to_string(self)?;
        file.write_all(start.as_bytes())?;
        let mut mark = 0;
        for (index, c) in json.char_indices() {
            if unsafe_char(c) || matches!(c, '<' | '>' | '&') {
                file.write_all(&json.as_bytes()[mark..index])?;
                write!(file, "\\u{:04x}", c as u32)?;
                mark = index + c.len_utf8();
            }
        }
        file.write_all(&json.as_bytes()[mark..])?;
        file.write_all(end.as_bytes())?;
        file.flush()?;
        drop(file);
        output
            .persist_noclobber(path)
            .context("Choose a new file for the private stock report.")?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stock::{Movement, Position};

    fn sample() -> Report {
        Report {
            as_of: "2026-03-03".into(),
            entity: Some("entity/atelier".into()),
            location: None,
            basis: Basis::Sample,
            status: Status::Differences,
            positions: vec![Position {
                entity: "entity/atelier".into(),
                location: "operations/locations/store".into(),
                item: "product/revisions/flour".into(),
                lot: "Café </script><script>prompt(5)</script>\u{1b}\u{202e}".into(),
                unit: "kg".into(),
                book: Some("123456789.123456789".into()),
                counted: Some("123456789.123456790".into()),
                difference: Some("0.000000001".into()),
                finding: Finding::Difference,
                movements: vec![Movement {
                    id: "operations/stock-movements/opening".into(),
                    date: "2026-03-01".into(),
                    sequence: 12,
                    kind: "opening".into(),
                    delta: "123456789.123456789".into(),
                    balance: "123456789.123456789".into(),
                }],
            }],
        }
    }

    #[test]
    fn terminal_preserves_precision_and_does_not_infer_missing_counts() {
        let mut report = sample();
        let text = report.text();
        assert!(text.contains("2026-03-01 #12  opening  +123456789.123456789 kg"));
        assert!(text.contains("Difference +0.000000001 kg"));
        assert!(!text.contains(['\u{1b}', '\u{202e}']));
        report.basis = Basis::FullCount;
        let position = &mut report.positions[0];
        position.counted = None;
        position.difference = None;
        position.finding = Finding::Missing;
        let text = report.text();
        assert!(text.contains("Count missing"));
        assert!(text.contains("Counted —   Difference —"));
    }

    #[test]
    fn private_report_round_trips_json_and_never_overwrites() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("stock.html");
        let report = sample();
        report.write_html(&path).unwrap();
        let source = std::fs::read_to_string(&path).unwrap();
        assert!(!source.contains("<script>prompt(5)"));
        assert!(!source.contains(['\u{1b}', '\u{202e}']));
        let data = source
            .split_once(r#"<script type="application/json" id="data">"#)
            .unwrap()
            .1
            .split_once("</script>")
            .unwrap()
            .0;
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(data).unwrap(),
            serde_json::to_value(&report).unwrap()
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o077, 0);
        }
        std::fs::write(&path, "prior audit").unwrap();
        assert!(report.write_html(&path).is_err());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "prior audit");
    }
}

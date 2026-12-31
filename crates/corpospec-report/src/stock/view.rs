use super::{Basis, Finding, Report, Status};
use anyhow::Result;
use std::{fmt::Write as _, path::Path};

use crate::private_html::unsafe_char;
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
            if let (Some(held), Some(usable)) = (&p.held, &p.usable) {
                writeln!(
                    out,
                    "  Held {}   Usable {}",
                    amount(Some(held), &unit, false),
                    amount(Some(usable), &unit, false)
                )
                .unwrap();
            }
            if p.movements.is_empty() {
                out.push_str("  No recorded movements for this position.\n");
            }
            for m in &p.movements {
                writeln!(
                    out,
                    "  {} #{}  {}  {}  →  {}  (held {})  [{}]",
                    clean(&m.date),
                    m.sequence,
                    clean(&m.kind),
                    amount(Some(&m.delta), &unit, true),
                    amount(Some(&m.balance), &unit, false),
                    amount(Some(&m.held), &unit, false),
                    clean(&m.id),
                )
                .unwrap();
            }
        }
        if !self.returns.is_empty() {
            out.push_str("\nCustomer returns · counted stock includes held units. Requests do not establish settlement.\n");
            for case in &self.returns {
                writeln!(
                    out,
                    "  {} · {} · {} · lot {} · opened {} · closed {}",
                    clean(&case.id),
                    clean(&case.customer),
                    clean(&case.shipment),
                    clean(&case.lot),
                    case.opened_on,
                    case.closed_on.as_deref().unwrap_or("—")
                )
                .unwrap();
                writeln!(
                    out,
                    "  Authorized {} · received {} · held {} · released {} · written off {} ({})",
                    case.authorized,
                    case.received,
                    case.held,
                    case.released,
                    case.written_off,
                    clean(&case.unit)
                )
                .unwrap();
                if let Some(claim) = &case.claim {
                    let requested = claim
                        .amount
                        .as_ref()
                        .map(|m| {
                            let n =
                                i128::from(m.minor) * (super::SCALE / 10_i128.pow(m.scale.into()));
                            format!(" {} {}", m.currency.0, super::decimal(n))
                        })
                        .unwrap_or_default();
                    writeln!(
                        out,
                        "  {:?} requested {}{}",
                        claim.kind, claim.requested_on, requested
                    )
                    .unwrap();
                }
            }
        }
        out.push_str("\nDifference = counted minus book. A dash means unavailable. An arrow shows the balance after a recorded movement.\n");
        out
    }

    pub fn write_html(&self, path: &Path) -> Result<()> {
        crate::private_html::write(include_str!("explorer.html"), self, path)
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
            returns: Vec::new(),
            positions: vec![Position {
                entity: "entity/atelier".into(),
                location: "operations/locations/store".into(),
                item: "product/revisions/flour".into(),
                lot: "Café </script><script>prompt(5)</script>\u{1b}\u{202e}".into(),
                unit: "kg".into(),
                book: Some("123456789.123456789".into()),
                held: Some("0".into()),
                usable: Some("123456789.123456789".into()),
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
                    held: "0".into(),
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

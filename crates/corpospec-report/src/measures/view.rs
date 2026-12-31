use super::{Comparison, Report};
use anyhow::Result;
use std::{collections::BTreeMap, fmt::Write as _, path::Path};

impl Report {
    pub fn write_html(&self, path: &Path) -> Result<()> {
        crate::private_html::write(include_str!("explorer.html"), self, path)
    }

    pub fn text(&self) -> String {
        let passed = self.checks.iter().filter(|r| r.passed).count();
        let mut out = format!(
            "{}\n{} · {} to {} · reviewed {}\n{} of {} checks passed\n",
            self.title,
            self.entity,
            self.start,
            self.end,
            self.as_of,
            passed,
            self.checks.len()
        );
        let index: BTreeMap<_, _> = self.values.iter().map(|v| (&v.id, v)).collect();
        for row in &self.checks {
            let comparison = match row.comparison {
                Comparison::Equals => "=",
                Comparison::AtLeast => "≥",
                Comparison::AtMost => "≤",
            };
            let label = if row.passed { "Pass" } else { "Review" };
            let a = index[&row.left];
            let b = index[&row.right];
            writeln!(
                out,
                "\n[{label}] {}\n  {}  {} {}   {comparison}   {}  {} {}   Difference {} {}",
                row.label, a.id, a.value, a.unit, b.id, b.value, b.unit, row.difference, a.unit
            )
            .unwrap();
        }
        out.push_str("\nEvidence and calculations\n");
        for row in &self.values {
            let mut proof = match (row.record.as_deref(), row.inputs.as_slice()) {
                (Some(path), _) => format!(
                    "{}{} · {}",
                    path,
                    row.pointer.as_deref().unwrap_or_default(),
                    row.detail
                ),
                (_, [left, right]) => {
                    let op = match row.kind {
                        "add" => "+",
                        "subtract" => "−",
                        "multiply" => "×",
                        "divide" => "÷",
                        other => other,
                    };
                    format!("{left} {op} {right}")
                }
                _ => "Assumption in plan".into(),
            };
            if let Some(d) = row.round_to {
                write!(proof, " · rounded to {d} decimal places").unwrap();
            }
            if row.company_scope {
                proof.push_str(" · company scope");
            }
            writeln!(
                out,
                "  {}  {} {} · {}\n    {}",
                row.id, row.value, row.unit, row.label, proof
            )
            .unwrap();
        }
        out.push_str("\nDifferences show the left value minus the right. Verify completeness and independent evidence separately.\n");
        out
    }
}

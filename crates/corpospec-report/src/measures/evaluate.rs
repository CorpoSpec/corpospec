use super::{
    Comparison, Finding, Op, Plan, Reading, Report, Source,
    math::Measure,
    sources::{Catalog, day},
};
use crate::inventory::Snapshot;
use anyhow::{Context, Result, ensure};
use corpospec_validate::layers::stock::visible_label;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
};

fn label(text: &str) -> Result<()> {
    ensure!(
        text.len() <= 256 && text.trim() == text && visible_label(text),
        "Use visible labels of at most 256 bytes without formatting controls."
    );
    Ok(())
}

fn id(text: &str) -> Result<()> {
    ensure!(
        text.len() <= 64
            && text.starts_with(|c: char| c.is_ascii_lowercase())
            && !text.ends_with('-')
            && !text.contains("--")
            && text
                .bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-'),
        "Use lowercase IDs beginning with a letter, up to 64 bytes with optional digits and hyphens."
    );
    Ok(())
}

// The mask tracks independent input identities through all intermediate
// calculations. Reusing an alias or comparing a calculation with itself
// cannot supply another observed value.
struct Item {
    value: Measure,
    dependencies: u128,
}

impl Plan {
    /// Evaluate a bounded plan on a stable, validated company snapshot.
    /// The caller of this SDK method is responsible for running all validation
    /// layers, as in Options::run, before using a result as a gate.
    pub fn evaluate(&self, snapshot: &Snapshot) -> Result<Report> {
        ensure!(
            (1..=128).contains(&self.inputs.len())
                && self.steps.len() <= 128
                && (1..=128).contains(&self.checks.len()),
            "Use 1–128 inputs, up to 128 steps and 1–128 checks."
        );
        label(&self.title)?;
        ensure!(
            day(&self.start)? <= day(&self.end)? && day(&self.end)? <= day(&self.as_of)?,
            "The measurement interval must end on or before the review date."
        );
        ensure!(
            snapshot.inventory().invalid == 0,
            "Invalid company records."
        );
        let mut catalog = Catalog::build(self, snapshot)?;
        let mut values = Vec::new();
        let mut env = BTreeMap::new();
        let mut observed = 0_u128;
        let mut used = BTreeSet::new();
        for (i, input) in self.inputs.iter().enumerate() {
            id(&input.id)?;
            label(&input.label)?;
            ensure!(!env.contains_key(input.id.as_str()), "Duplicate input ID.");
            let bit = 1_u128 << i;
            let (value, row, dependencies) = catalog
                .read(input, bit)
                .with_context(|| format!("Input {} is unavailable", input.id))?;
            if !matches!(input.source, Source::Assumption { .. }) {
                observed |= dependencies;
            }
            values.push(row);
            env.insert(
                input.id.as_str(),
                Item {
                    value,
                    dependencies,
                },
            );
        }
        for step in &self.steps {
            id(&step.id)?;
            label(&step.label)?;
            ensure!(
                !env.contains_key(step.id.as_str()),
                "Input and step IDs must be unique."
            );
            let a = env
                .get(step.left.as_str())
                .context("Left operand must name an earlier value.")?;
            let b = env
                .get(step.right.as_str())
                .context("Right operand must name an earlier value.")?;
            let sources_a = a.dependencies & observed;
            let sources_b = b.dependencies & observed;
            let dependencies = a.dependencies | b.dependencies;
            ensure!(
                !matches!(step.op, Op::Subtract | Op::Divide)
                    || sources_a == 0
                    || sources_a != sources_b,
                "Subtraction and division need distinct evidence or an explicit assumption."
            );
            ensure!(
                !(matches!(step.op, Op::Multiply)
                    && sources_a != sources_b
                    && ((sources_a == 0 && a.value.is_zero())
                        || (sources_b == 0 && b.value.is_zero())))
                    && !(matches!(step.op, Op::Divide)
                        && sources_a == 0
                        && a.value.is_zero()
                        && sources_b != 0),
                "A zero assumption cannot erase the measured value."
            );
            let (kind, amount) = match step.op {
                Op::Add => ("add", a.value.add(&b.value)),
                Op::Subtract => ("subtract", a.value.sub(&b.value)),
                Op::Multiply => ("multiply", a.value.mul(&b.value)),
                Op::Divide => ("divide", a.value.div(&b.value)),
            };
            let mut value = amount.with_context(|| format!("Cannot calculate {}", step.id))?;
            if let Some(places) = step.round_to {
                value = value.round(places)?;
            }
            used.extend([step.left.as_str(), step.right.as_str()]);
            values.push(Reading {
                id: step.id.clone(),
                label: step.label.clone(),
                value: value.display(),
                unit: value.unit(),
                kind,
                inputs: vec![step.left.clone(), step.right.clone()],
                record: None,
                pointer: None,
                detail: String::new(),
                company_scope: false,
                round_to: step.round_to,
            });
            env.insert(
                step.id.as_str(),
                Item {
                    value,
                    dependencies,
                },
            );
        }
        let mut checks = Vec::new();
        let mut labels = BTreeSet::new();
        for rule in &self.checks {
            label(&rule.label)?;
            ensure!(
                labels.insert(&rule.label),
                "Give each comparison a distinct label."
            );
            let a = env
                .get(rule.left.as_str())
                .context("Missing measured value.")?;
            let b = env
                .get(rule.right.as_str())
                .context("Missing comparison value.")?;
            ensure!(
                a.dependencies & observed != 0,
                "A measurement must depend on recorded evidence."
            );
            ensure!(
                (a.dependencies ^ b.dependencies) & observed != 0,
                "The two sides need distinct evidence. Use an explicit assumption for a fixed target."
            );
            let order = a.value.compare(&b.value).with_context(|| {
                format!(
                    "Incompatible comparison of {} and {}",
                    rule.left, rule.right
                )
            })?;
            let passed = match rule.comparison {
                Comparison::Equals => order == Ordering::Equal,
                Comparison::AtLeast => order != Ordering::Less,
                Comparison::AtMost => order != Ordering::Greater,
            };
            let difference = a.value.sub(&b.value)?.display();
            used.extend([rule.left.as_str(), rule.right.as_str()]);
            checks.push(Finding {
                label: rule.label.clone(),
                left: rule.left.clone(),
                right: rule.right.clone(),
                comparison: rule.comparison,
                difference,
                passed,
            });
        }
        // References only point backwards, so every node being used means
        // every chain must end in at least one reported check.
        ensure!(
            used.len() == env.len(),
            "Remove unused inputs and steps or reference them in a check."
        );
        Ok(Report {
            title: self.title.clone(),
            entity: self.entity.clone(),
            start: self.start.clone(),
            end: self.end.clone(),
            as_of: self.as_of.clone(),
            passed: checks.iter().all(|r| r.passed),
            values,
            checks,
        })
    }
}

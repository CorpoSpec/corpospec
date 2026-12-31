//! Evidence supplied for customer and supplier relationships, experiments
//! and releases. Layer 3 handles reference shape and target type. Only draw
//! conclusions from comparable, locally identified records here.
use super::{foundation::Record, organization::Index};

mod agreements;
mod experiments;
mod releases;

type Check = Result<(), &'static str>;

pub(super) fn validate(records: &[Record<'_>], errors: &mut Vec<String>) {
    let index = Index::new(records);
    for record in records {
        let result = match record.slug {
            "customer" | "vendor" => agreements::check(record, &index),
            "ab-experiment" => experiments::check(record.value, &index),
            "release-record" => releases::check(record.value, &index),
            _ => continue,
        };
        if let Err(message) = result {
            errors.push(format!("Layer 4: {}: {message}", record.path));
        }
    }
}

#[cfg(test)]
fn issues(rows: &[(&str, &str, serde_json::Value)]) -> String {
    let records: Vec<_> = rows
        .iter()
        .map(|(slug, path, value)| Record { slug, path, value })
        .collect();
    let mut errors = Vec::new();
    validate(&records, &mut errors);
    errors.join("\n")
}

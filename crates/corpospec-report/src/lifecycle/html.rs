use super::{Assessment, Snapshot};
use anyhow::Result;

impl Snapshot {
    /// Self-contained report. The payload includes stage labels, schema metadata,
    /// field counts and rule results, never serialized company documents.
    pub fn html(&self, assessment: &Assessment) -> Result<String> {
        let data = serde_json::to_string(&(assessment, self.inventory()))?
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('&', "\\u0026");
        Ok(include_str!("explorer.html").replacen("REPORT_DATA", &data, 1))
    }
}

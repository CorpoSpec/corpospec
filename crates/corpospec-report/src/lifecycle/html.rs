use super::{Assessment, Inventory, Snapshot};
use anyhow::Result;

impl Snapshot {
    /// Self-contained report. The payload includes stage labels, schema metadata,
    /// field counts and rule results, never serialized company documents.
    pub fn html(&self, assessment: &Assessment) -> Result<String> {
        self.inventory().html(assessment)
    }
}

impl Inventory {
    /// Write only aggregate counts, never document values or source names.
    pub fn write_catalog(&self, path: &std::path::Path) -> Result<()> {
        use anyhow::Context;
        use std::io::Write;
        let html = self.html(&Assessment::catalog(self))?;
        let mut file =
            std::fs::File::create_new(path).context("Choose a new path for the HTML report.")?;
        file.write_all(html.as_bytes())?;
        file.sync_all()?;
        Ok(())
    }

    fn html(&self, assessment: &Assessment) -> Result<String> {
        let data = serde_json::to_string(&(assessment, self))?
            .replace('<', "\\u003c")
            .replace('>', "\\u003e")
            .replace('&', "\\u0026");
        Ok(include_str!("explorer.html").replacen("REPORT_DATA", &data, 1))
    }
}

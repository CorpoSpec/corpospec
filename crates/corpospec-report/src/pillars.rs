//! Compare a company's chosen scope with its records. The public output
//! contains registered vocabulary and counts only, never values or file names.
use crate::inventory::{Snapshot, matches_path, populated};
use anyhow::{Context, Result, ensure};
use corpospec_types::{
    Pillar,
    foundation::{CompanyModel, PillarMode},
};
use corpospec_validate::{
    InsightFilter, layers::foundation::model_errors, runner::run_structured_with_dir,
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    path::Path,
};

#[derive(Debug, Serialize)]
pub struct Assessment {
    pub model_present: bool,
    pub validation_errors: usize,
    pub invalid_records: usize,
    pub local_records: usize,
    /// None means that there was no usable operating model.
    pub requirements_met: Option<bool>,
    pub pillars: BTreeMap<&'static str, PillarAssessment>,
}
#[derive(Debug, Serialize)]
pub struct PillarAssessment {
    pub declared: bool,
    pub mode: Option<PillarMode>,
    pub records: usize,
    pub types_used: usize,
    pub types_available: usize,
    pub invalid: usize,
    pub extensions: usize,
    pub checks: Vec<Check>,
    pub gaps: Vec<&'static str>,
}
#[derive(Debug, Serialize)]
pub struct Check {
    pub schema: String,
    pub entity_scoped: bool,
    pub minimum: u32,
    pub fields: Vec<String>,
    pub qualifying: usize,
    pub passed: bool,
}

impl Assessment {
    pub fn load(root: &Path, dir: &str) -> Result<Self> {
        let snap = Snapshot::load(&root.join(dir))?;
        let validation = run_structured_with_dir(root, None, dir, InsightFilter::None)?;
        let inv = snap.inventory();
        let manifest = &snap.documents["manifest"][0];
        let declared: BTreeSet<_> = manifest["pillars"]
            .as_array()
            .context("Invalid pillar list.")?
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        let profile = snap
            .documents
            .get("company-model")
            .and_then(|docs| docs.first());
        let model = profile.and_then(|v| serde_json::from_value::<CompanyModel>(v.clone()).ok());
        // Only echo field names after verifying they are canonical.
        let approved = model
            .as_ref()
            .filter(|m| model_errors(m, &declared).is_empty());
        let mut pillars = BTreeMap::new();
        let mut met = inv.invalid == 0
            && validation.passed
            && approved.is_some_and(|m| m.pillars.iter().any(|p| !p.requirements.is_empty()));
        for pillar in Pillar::all() {
            let name = pillar.directory();
            let mut row = PillarAssessment {
                declared: declared.contains(name),
                mode: None,
                records: 0,
                types_used: 0,
                types_available: 0,
                invalid: 0,
                extensions: 0,
                checks: vec![],
                gaps: vec![],
            };
            for (slug, usage) in &inv.roots {
                if usage.pillar != name || slug == "company-model" {
                    continue;
                }
                row.types_available += 1;
                row.types_used += usize::from(usage.records > 0);
                row.records += usage.records;
                row.invalid += usage.invalid;
                row.extensions += usage.extensions;
            }
            if row.invalid > 0 {
                row.gaps.push("invalid_records");
            }
            if row.declared && row.records == 0 {
                row.gaps.push("declared_without_records");
            }
            if !row.declared && row.records > 0 {
                row.gaps.push("undeclared_records");
            }
            if let Some(p) = approved.and_then(|m| m.pillars.iter().find(|p| p.pillar == *pillar)) {
                row.mode = Some(p.mode);
                if p.mode == PillarMode::Planned {
                    row.gaps.push("planned");
                }
                if p.mode == PillarMode::NotApplicable && row.records > 0 {
                    row.gaps.push("scope_conflict");
                    met = false;
                }
                for goal in &p.requirements {
                    let qualifying = snap
                        .documents
                        .get(goal.schema.as_str())
                        .into_iter()
                        .flatten()
                        .filter(|d| {
                            let key = if goal.schema == "entity" {
                                "id"
                            } else {
                                "entity"
                            };
                            goal.entity.as_ref().is_none_or(|id| d[key] == id.0)
                                && goal
                                    .fields
                                    .iter()
                                    .all(|field| matches_path(d, field, true, &populated))
                        })
                        .count();
                    let passed = qualifying >= goal.minimum as usize;
                    met &= passed;
                    row.checks.push(Check {
                        schema: goal.schema.clone(),
                        entity_scoped: goal.entity.is_some(),
                        fields: goal.fields.clone(),
                        minimum: goal.minimum,
                        qualifying,
                        passed,
                    });
                }
                if row.checks.iter().any(|check| !check.passed) {
                    row.gaps.push("minimum_not_met");
                }
            } else {
                row.gaps.push("unassessed");
            }
            pillars.insert(name, row);
        }
        Ok(Self {
            model_present: profile.is_some() || inv.roots["company-model"].invalid > 0,
            validation_errors: validation.total_errors,
            invalid_records: inv.invalid,
            local_records: inv.unmapped,
            requirements_met: approved.map(|_| met),
            pillars,
        })
    }

    pub fn enforce(&self) -> Result<()> {
        ensure!(
            self.requirements_met == Some(true),
            "Require a valid governance/model.yaml and a matching company review. Check pillar gaps and run validate."
        );
        Ok(())
    }

    pub fn text(&self) -> String {
        let mut text = format!(
            "Company scope   {}   {} local records   {} invalid records   {} validation errors\n",
            self.verdict(),
            self.local_records,
            self.invalid_records,
            self.validation_errors
        );
        for (name, row) in &self.pillars {
            writeln!(
                text,
                "{name:16} {:15} {:4} records   {:2}/{:2} types   {}",
                row.label(),
                row.records,
                row.types_used,
                row.types_available,
                row.gaps.join(", ")
            )
            .unwrap();
            for check in &row.checks {
                writeln!(
                    text,
                    "    {}   {}{}   {} qualifying, minimum {}",
                    if check.passed { "OK" } else { "HOLD" },
                    check.schema,
                    if check.entity_scoped {
                        " (entity scope)"
                    } else {
                        ""
                    },
                    check.qualifying,
                    check.minimum
                )
                .unwrap();
            }
        }
        text
    }
    fn verdict(&self) -> &'static str {
        match self.requirements_met {
            Some(true) => "Requirements met",
            Some(false) => "Review required",
            None if self.model_present => "Invalid model",
            None => "No model supplied",
        }
    }
}
impl PillarAssessment {
    fn label(&self) -> &'static str {
        match self.mode {
            Some(PillarMode::Maintained) => "Maintained",
            Some(PillarMode::Outsourced) => "Outsourced",
            Some(PillarMode::Planned) => "Planned",
            Some(PillarMode::NotApplicable) => "Not applicable",
            None if self.declared => "Declared",
            None => "Unassessed",
        }
    }
}

impl Assessment {
    pub fn write_html(&self, path: &Path) -> Result<()> {
        use std::io::Write;
        let text = self.html();
        let mut file =
            std::fs::File::create_new(path).context("Choose a new file for the pillar review.")?;
        file.write_all(text.as_bytes())?;
        Ok(())
    }

    fn html(&self) -> String {
        fn escape(s: &str) -> String {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
        }
        let mut out = String::from(
            r##"<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline';base-uri 'none';form-action 'none'">
<title>Pillar review · CorpoSpec</title>
<style>
*{box-sizing:border-box}body{margin:auto;background:#f6f7f4;color:#163134;max-width:76rem;padding:clamp(1rem,3vw,3rem);font:1rem/1.55 system-ui,sans-serif;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
header{background:#103e40;color:white;border-radius:1rem;padding:clamp(1rem,4vw,3rem)}small{letter-spacing:.09em;text-transform:uppercase;font-weight:650}
h1{font-size:clamp(1.8rem,5vw,3rem);letter-spacing:-.04em;margin:.4rem 0}h2{font-size:1.2rem;margin:0 auto 0 0;text-transform:capitalize}p{margin:.5rem 0}
main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,21rem),1fr));gap:.9rem;margin:1.25rem 0}article{background:white;padding:1.25rem;border-radius:.75rem;border:1px solid #dce4df;break-inside:avoid}
div{display:flex;flex-wrap:wrap;align-items:center;gap:.35rem}b{font-size:.85rem;background:#eaf1ee;color:#164540;border-radius:.25rem;padding:.15rem .45rem}
.hold{background:#ffebcc;color:#723506}progress{width:100%;height:.55rem;accent-color:#15736b}
details{border-top:1px solid #dce4df;margin-top:1rem;padding-top:.75rem}summary{cursor:pointer;font-weight:600}summary:focus-visible{outline:3px solid #237770}
code{font-size:.9rem}footer{color:#39565b}
@media print{body{padding:0;background:white}header{background:white;color:inherit}main{grid-template-columns:1fr 1fr}details{display:block}}
</style><header><small>CorpoSpec &nbsp; / &nbsp; Pillar review</small>"##,
        );
        let checks = self.pillars.values().flat_map(|p| &p.checks);
        let total = checks.clone().count();
        let matched = checks.filter(|c| c.passed).count();
        write!(out,"<h1>{}</h1><p>{matched} of {total} record requirements met · {} validation errors · {} invalid records · {} local records outside the registry</p></header><p>Bars show the record types used in each pillar. Each business chooses which types it needs.</p><main>",self.verdict(),self.validation_errors,self.invalid_records,self.local_records).unwrap();
        for (name, row) in &self.pillars {
            write!(out,r#"<article><div><h2>{name}</h2><b>{}</b></div><p>{} records · {} of {} types</p><progress aria-label="{name} types used" value="{}" max="{}"></progress>"#,row.label(),row.records,row.types_used,row.types_available,row.types_used,row.types_available).unwrap();
            if row.extensions > 0 {
                write!(out, "<p>{} records with custom fields</p>", row.extensions).unwrap();
            }
            for gap in &row.gaps {
                if matches!(*gap, "planned" | "unassessed") {
                    continue;
                }
                write!(
                    out,
                    r#"<p><b class="hold">{}</b></p>"#,
                    gap.replace('_', " ")
                )
                .unwrap();
            }
            if !row.checks.is_empty() {
                let attr = if row.checks.iter().any(|c| !c.passed) {
                    " open"
                } else {
                    ""
                };
                write!(
                    out,
                    "<details{attr}><summary>Record requirements ({})</summary>",
                    row.checks.len()
                )
                .unwrap();
                for check in &row.checks {
                    write!(
                        out,
                        "<p><strong>{}</strong> · {} of {} required<br><code>{}</code>",
                        if check.passed { "Met" } else { "Hold" },
                        check.qualifying,
                        check.minimum,
                        escape(&check.schema)
                    )
                    .unwrap();
                    if check.entity_scoped {
                        out.push_str(" · entity scope");
                    }
                    if !check.fields.is_empty() {
                        write!(out, "<br>{}", escape(&check.fields.join(", "))).unwrap();
                    }
                    out.push_str("</p>");
                }
                out.push_str("</details>");
            }
            out.push_str("</article>");
        }
        out.push_str("</main><footer>Counts exclude invalid documents, the manifest and the scope declaration. Planned and unassessed work remains open. Use <code>report fields --sources</code> locally to locate extensions.</footer></html>");
        out
    }
}

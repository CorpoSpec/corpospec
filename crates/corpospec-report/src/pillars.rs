//! Compare a company's chosen scope with its records. The public output
//! contains registered vocabulary and counts only, never values or file names.
mod connections;
mod selection;
use crate::inventory::{Snapshot, matches_path, populated};
use anyhow::{Context, Result, ensure};
pub use connections::Connections;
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
    /// Absent if the graph could not be resolved. No identities or dynamic labels.
    pub connections: Option<Connections>,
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
        Self::with_links(root, dir, &[])
    }

    /// Require every selected source record to point directly to
    /// at least one target of the chosen type. A [field=value] condition
    /// after the source slug selects a nonempty subset by schema enum or
    /// boolean. Never infer a missing link or default an omitted boolean.
    pub fn with_links(root: &Path, dir: &str, rules: &[String]) -> Result<Self> {
        let company = root.join(dir);
        let snap = if rules.is_empty() {
            Snapshot::load(&company)?
        } else {
            Snapshot::load_registered(&company)?
        };
        let parsed = connections::parse(&snap, rules)?;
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
                        .evidence(&goal.schema)
                        .iter()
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
        // Keep the scope review available on invalid or ambiguous checkouts.
        // A requested link requirement always fails closed.
        let connections = Connections::read(&snap, parsed).ok();
        met &= rules.is_empty() || connections.as_ref().is_some_and(Connections::met);
        Ok(Self {
            connections,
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
            "Require a valid governance/model.yaml and a matching company review. Check pillar gaps, requested links and validation."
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
        if let Some(graph) = &self.connections {
            for (label, view) in [
                ("Business records", &graph.all),
                ("Without entity", &graph.without_entity),
                ("Without entity, person or role", &graph.without_directory),
            ] {
                writeln!(
                    text,
                    "{label}   {} records   {} directed pairs   {} groups   {} isolated",
                    view.records, view.pairs, view.components, view.isolated
                )
                .unwrap();
            }
            writeln!(
                text,
                "{} broken references across the checkout. Run report links to inspect.",
                graph.broken
            )
            .unwrap();
            if !graph.requirements.is_empty() {
                text.push_str("Link rules examine all entities. Sources can share a target or refer to another entity. Any broken reference blocks this review.\n");
            }
            for rule in &graph.requirements {
                writeln!(
                    text,
                    "    {}   {}{}{} → {}   {} of {} sources",
                    if rule.passed { "OK" } else { "HOLD" },
                    rule.source,
                    rule.selection
                        .as_ref()
                        .map(|s| s.label())
                        .unwrap_or_default(),
                    rule.field
                        .as_deref()
                        .map_or_else(String::new, |f| format!(".{f}")),
                    rule.target,
                    rule.qualifying,
                    rule.records
                )
                .unwrap();
                if let Some(scope) = &rule.selection {
                    writeln!(text, "         {}", scope.summary(rule.records)).unwrap();
                }
            }
        } else {
            text.push_str("Connections unavailable. Check validation, identity conflicts and graph limits with report links.\n");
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
        crate::private_html::write(&self.html(), self, path)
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
<meta http-equiv="Content-Security-Policy" content="default-src 'none';script-src 'unsafe-inline';style-src 'unsafe-inline';base-uri 'none';form-action 'none'">
<title>Pillar review · CorpoSpec</title>
<style>
*{box-sizing:border-box}body{margin:auto;background:#f6f7f4;color:#163134;max-width:76rem;padding:clamp(1rem,3vw,3rem);font:1rem/1.55 system-ui,sans-serif;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
header{background:#103e40;color:white;border-radius:1rem;padding:clamp(1rem,2.4vw,1.8rem)}small{letter-spacing:.09em;text-transform:uppercase;font-weight:650}
h1{font-size:clamp(1.8rem,5vw,3rem);letter-spacing:-.04em;margin:.4rem 0}h2{font-size:1.2rem;margin:0 auto 0 0;text-transform:capitalize}p{margin:.5rem 0}
main{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,21rem),1fr));gap:.9rem;margin:1.25rem 0}article{background:white;padding:1.25rem;border-radius:.75rem;border:1px solid #dce4df;break-inside:avoid}
div{display:flex;flex-wrap:wrap;align-items:center;gap:.35rem}b{font-size:.85rem;background:#eaf1ee;color:#164540;border-radius:.25rem;padding:.15rem .45rem}
.hold{background:#ffebcc;color:#723506}progress{width:100%;height:.55rem;accent-color:#15736b}
details{border-top:1px solid #dce4df;margin-top:1rem;padding-top:.75rem}summary{cursor:pointer;font-weight:600}summary:focus-visible{outline:3px solid #237770}
code{font-size:.9rem}footer{color:#39565b}
.network{margin:1rem 0 1.8rem;border:1px solid #d5dfdd;padding:clamp(.85rem,2.4vw,2rem);background:white;border-radius:1rem}
.network h2{text-transform:none;font-size:1.55rem;letter-spacing:-.03em}
.network h3{margin:0 0 .65rem;font-size:1.12rem}
.network p{max-width:76ch}
.network div{display:block}
.network [hidden],#print-choice{display:none}
.network label{display:flex;align-items:center;gap:.6rem;flex-wrap:wrap;font-weight:600;margin:1rem 0}
.network button,.network select{font:inherit;min-height:44px;background:white;color:inherit;cursor:pointer}
.network select{padding:.5rem .7rem;border:1px solid #678784;border-radius:.5rem;min-width:0;max-width:100%;font-weight:400}
.network :is(button,select):focus-visible{outline:3px solid #126d60;outline-offset:2px}
#stats{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(100%,7.5rem),1fr));border-radius:.7rem;overflow:hidden;background:#eaf1ee;gap:0}
#stats>span{display:flex;flex-direction:column;padding:.75rem 1rem;font-size:.88rem}
#stats strong{font-size:1.55rem;font-weight:600}
.network .hint{color:#405e5c;font-size:.9rem}
.network .landscape{display:grid;grid-template-columns:repeat(2,minmax(0,1fr));align-items:start;gap:clamp(1rem,3vw,3rem);margin:1.4rem 0 1rem;border-top:1px solid #dce4df;padding-top:1.4rem}
#destinations button{display:grid;grid-template-columns:7.7rem 1fr 2.7rem;align-items:center;gap:.6rem;text-align:left;width:100%;font-size:.92rem;padding:.45rem;border:1px solid transparent;border-radius:.45rem;margin-top:.18rem}
#destinations strong{text-align:right;font-size:.9rem}
#destinations button:hover{background:#f2f6f4}
#destinations button[aria-pressed=true]{border-color:#126d60;background:#e6f4ee;font-weight:650}
.track,.track span{display:block;background:#e1e9e6;height:.65rem}
.track span{background:#20766d}
#rules{margin-top:1.5rem}#rules p:has(code){display:flex;flex-wrap:wrap;gap:.3rem .7rem;align-items:baseline;border-top:1px solid #d5dfdd;padding:.65rem 0;break-inside:avoid}
#rules code{min-width:0;flex:1 1 32rem}#rules span{font-weight:600}
#rules small{flex-basis:100%;text-transform:none;letter-spacing:normal;font-weight:400;font-size:.92rem}
#routes article{border:0;border-bottom:1px solid #dce4df;padding:.7rem 0;border-radius:0}
#routes code{font-size:.94rem;font-weight:600}
#routes p,.partial{font-size:.86rem;margin:.25rem 0 0}
#routes{max-height:33rem;overflow:auto;scrollbar-gutter:stable}
#routes:focus-visible{outline:3px solid #126d60}
.partial{color:#83410d}
#alone div{display:flex;gap:.7rem}
@media(max-width:48rem){.network h2{font-size:1.26rem}.network .landscape{grid-template-columns:100%}#stats{grid-template-columns:repeat(2,minmax(0,1fr))}#stats>span{padding:.65rem}#routes{max-height:none;overflow:visible}#destinations button{grid-template-columns:7.3rem 1fr 2.4rem;font-size:.88rem}}
@media(prefers-color-scheme:dark){body{background:#0b1c20;color:#e3efea;color-scheme:dark}
article,.network,.network select,.network button{background:#122a2c;border-color:#42716b}
header{background:#164942}
footer,.network .hint{color:#bfdbd2}
#stats,#destinations button:hover,b{background:#204440;color:#e3efea}
#destinations button[aria-pressed=true]{background:#24514a;border-color:#8ad6be}
.network :is(button,select):focus-visible,summary:focus-visible,#routes:focus-visible{outline-color:#98ecd2}
.track{background:#3a5756}.track span{background:#75c9b0}.partial{color:#ffcb98}
#routes article,.network .landscape,details{border-color:#42716b}}
@media print{body{padding:0}body,header,article,.network{background:white;color:#163134}header,.network{padding:.65rem}
.network .landscape,.network label,#alone{display:none}#print-choice{display:block}
#stats{display:grid;grid-template-columns:repeat(6,1fr);background:white;color:#163134}
.network .hint,footer{color:#354e4a}
main{grid-template-columns:1fr 1fr}details{display:block}}
</style><header><small>CorpoSpec &nbsp; / &nbsp; Pillar review</small>"##,
        );
        let checks = self.pillars.values().flat_map(|p| &p.checks);
        let total = checks.clone().count();
        let matched = checks.filter(|c| c.passed).count();
        write!(out,"<h1>{}</h1><p>{matched} of {total} record requirements met · {} validation errors · {} invalid records · {} local records outside the registry</p></header>",self.verdict(),self.validation_errors,self.invalid_records,self.local_records).unwrap();
        // Keep the scope of each rule and every reason for a hold visible
        // in print and to readers with scripts disabled.
        if let Some(graph) = &self.connections {
            if graph.broken > 0 {
                let noun = if graph.broken == 1 {
                    "reference"
                } else {
                    "references"
                };
                let effect = if graph.requirements.is_empty() {
                    "across the checkout"
                } else if graph.broken == 1 {
                    "blocks this review"
                } else {
                    "block this review"
                };
                write!(out, r#"<p><b class="hold">{} broken {noun} {effect}</b> Run <code>report links</code> to inspect.</p>"#, graph.broken).unwrap();
            }
            if !graph.requirements.is_empty() {
                out.push_str(r#"<section id="rules"><h2>Required links</h2><p>These checks examine all entities. Sources can share a target or refer to another entity. Any broken reference in the checkout blocks this review.</p>"#);
                for rule in &graph.requirements {
                    let field = rule
                        .field
                        .as_deref()
                        .map_or_else(String::new, |f| format!(".{}", escape(f)));
                    let label = if rule.passed {
                        "<b>Met</b>"
                    } else {
                        r#"<b class="hold">Hold</b>"#
                    };
                    let condition = rule
                        .selection
                        .as_ref()
                        .map(|s| escape(&s.label()))
                        .unwrap_or_default();
                    write!(out,"<p>{label}<code>{}{condition}{field} → {}</code><span>{} of {} source records</span>",escape(rule.source),escape(rule.target),rule.qualifying,rule.records).unwrap();
                    if let Some(scope) = &rule.selection {
                        write!(out, "<small>{}</small>", scope.summary(rule.records)).unwrap();
                    }
                    out.push_str("</p>");
                }
                out.push_str("</section>");
            }
        } else {
            out.push_str("<p>Connections unavailable. Check validation, identity conflicts and graph limits with <code>report links</code>.</p>");
        }
        out.push_str(include_str!("pillars/connections.html"));
        out.push_str("<p>Bars show the record types used in each pillar. Each business chooses which types it needs.</p><main>");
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

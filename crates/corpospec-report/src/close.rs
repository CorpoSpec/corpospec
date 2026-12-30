//! Standalone period-close report. It deliberately omits statement bodies,
//! keys, signatures and source references.
use corpospec_ontology::close::Report;
use std::fmt::Write as _;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
fn grouped(amount: i64) -> String {
    let raw = amount.unsigned_abs().to_string();
    let mut out = String::new();
    if amount < 0 {
        out.push('−');
    }
    for (i, c) in raw.chars().enumerate() {
        if i > 0 && (raw.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}
fn state(pass: bool) -> &'static str {
    if pass {
        r#"<b class="yes">Pass</b>"#
    } else {
        r#"<b class="hold">Hold</b>"#
    }
}
pub mod group;
fn shell(title: &str) -> String {
    String::from(
        r#"<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none';style-src 'unsafe-inline';base-uri 'none';form-action 'none'">
<title>Group close · CorpoSpec</title>
<style>
*{box-sizing:border-box}body{margin:auto;max-width:72rem;padding:clamp(1rem,4vw,3rem);background:#f4f6f7;color:#152637;font:1rem/1.5 system-ui,sans-serif;font-variant-numeric:tabular-nums;overflow-wrap:anywhere}
h1,h2,p{margin:0 0 .6rem}h1{font-size:clamp(1.7rem,5vw,3rem);letter-spacing:-.04em}h2{font-size:1.2rem}header{background:#122c41;color:white;padding:2rem;border-radius:1rem}
section,details,article{background:white;border:1px solid #d5dfe6;margin-top:1rem;padding:1.15rem;border-radius:.75rem}
.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(min(12rem,100%),1fr));gap:0 1rem}
strong{font-size:1.45rem;display:block}b{font-size:.87rem;font-weight:650;padding:.15rem .5rem;border-radius:.4rem;display:inline-block}
.yes{background:#daf1e7;color:#085737}.hold{background:#ffe5ce;color:#8b3100}
.scroll{overflow:auto}table{border-collapse:collapse;min-width:100%;text-align:left}th,td{border-bottom:1px solid #e4e9ec;padding:.55rem .65rem;vertical-align:top}
th,small{font-size:.88rem;color:#425870}td{min-width:7rem}td:first-child,th[scope=row]{min-width:10rem}
summary{cursor:pointer;font-weight:650}summary:focus-visible,.scroll:focus-visible{outline:3px solid #00767a}
progress{width:100%;accent-color:#087152}footer{margin-top:1.4rem}
@media print{body{padding:0;background:white}header{color:inherit;background:white}article,tr{break-inside:avoid}.scroll{overflow:visible}table{font-size:9pt;table-layout:fixed;width:100%}}
.numeric{text-align:right}td.numeric{white-space:nowrap}progress{display:block;margin-top:.45rem;height:.6rem}
@media print{td.numeric{white-space:normal;overflow-wrap:anywhere}td,td:first-child,th[scope=row]{min-width:0}}
</style><main>"#,
    ).replace("Group close ·",&format!("{} ·",escape(title)))
}

pub fn html(r: &Report) -> String {
    let b = &r.consolidation;
    let s = &b.statements;
    let mut out = shell("Group close");
    write!(out,r#"<header>CorpoSpec &nbsp; / &nbsp; Group close &nbsp; {}<h1>{}</h1><p>{} to {} · Reviewed as of {}</p>All amounts in minor units. Group statements in {}.</header><div class="grid">"#,state(r.passed),escape(&b.id),escape(&b.start),escape(&b.end),escape(&r.evidence.as_of),escape(&b.reporting_currency)).unwrap();
    for (name, value) in [
        ("Cash", s.cash),
        ("Net income", s.net_income),
        ("Liabilities", s.liabilities),
        ("Equity", s.equity),
    ] {
        write!(
            out,
            "<article>{name}<strong>{}</strong></article>",
            grouped(value)
        )
        .unwrap();
    }
    out.push_str("</div><section><h2>Review queue</h2>");
    for (name, pass) in [
        ("Financing", r.financing.passed),
        ("Expansion", r.expansion.passed),
        ("Books", b.passed),
        ("Observations", r.evidence.passed),
    ] {
        write!(out, "<p>{} {name}</p>", state(pass)).unwrap();
    }
    for d in &r.differences {
        write!(out, "<p>{}</p>", escape(d)).unwrap();
    }
    for d in &b.differences {
        write!(out, "<p>{}</p>", escape(&d.to_string())).unwrap();
    }
    for id in &r.evidence.unexpected {
        write!(out, "<p>Unexpected event {}</p>", escape(id)).unwrap();
    }
    let e = &r.evidence;
    let n = e.checks.len();
    let count = e.checks.iter().filter(|c| c.passed).count();
    write!(out,r#"</section><section><h2>Cash movements</h2><p>{count} of {n} confirmed · {} sources required per movement</p>
<progress aria-label="Confirmed movements" value="{count}" max="{n}"></progress>
<div class="scroll" tabindex="0" role="region" aria-label="Movement details"><table><thead><tr><th>Posting</th><th>Date</th><th>Entity / account</th><th>Amount</th><th>Confirmed by</th><th>Disputed by</th></tr></thead><tbody>"#,e.quorum).unwrap();
    let index: std::collections::BTreeMap<_, _> = e.checks.iter().map(|c| (&c.id, c)).collect();
    for p in &b.postings {
        if let Some(c) = index.get(&p.id) {
            write!(out,"<tr><td>{} {}</td><td>{}</td><td>{} / {}</td><td>{} {}</td><td>{}</td><td>{}</td></tr>",state(c.passed),escape(&p.id),escape(&p.date),escape(&p.entity),escape(&p.account),escape(&p.currency),grouped(p.amount),escape(&c.confirmed_by.join(", ")),escape(&c.contradicted_by.join(", "))).unwrap();
        }
    }
    out.push_str("</tbody></table></div></section><details open><summary>Consolidated result and eliminations</summary>");
    write!(out,"<p>Revenue {} · Expenses {} · Translation reserve {} · Rounding reserve {} · Balance difference {}</p>",s.revenue,s.expenses,s.translation_reserve,s.rounding_reserve,s.difference).unwrap();
    for row in &b.eliminations {
        write!(
            out,
            "<p>{} · {} / {} ↔ {} / {} · {}</p>",
            escape(&row.id),
            escape(&row.debit_entity),
            escape(&row.debit_account),
            escape(&row.credit_entity),
            escape(&row.credit_account),
            row.amount
        )
        .unwrap();
    }
    out.push_str("</details><details><summary>Funding and ownership</summary>");
    for m in &r.financing.months {
        write!(
            out,
            "<p>{} {} · Cash {} {} · Principal {} · Runway {} months</p>",
            state(m.passed),
            escape(&m.date),
            escape(&r.financing.currency),
            m.closing_cash,
            m.principal,
            m.runway_months
        )
        .unwrap();
    }
    for h in &r.financing.ownership {
        write!(
            out,
            "<p>{} · {} → {} shares ({:+} basis points)</p>",
            escape(&h.holder),
            h.opening_shares,
            h.closing_shares,
            h.change_bps
        )
        .unwrap();
    }
    out.push_str("</details><details><summary>Expansion scenarios</summary>");
    let x = &r.expansion;
    for case in &x.scenarios {
        let selected = if case.id == x.selected {
            " · Selected"
        } else {
            ""
        };
        write!(
            out,
            "<p>{} {}{selected} · Local cash {} {} · Parent receipts {} {}</p>",
            state(case.passed),
            escape(&case.id),
            escape(&x.local.currency),
            case.closing_cash,
            escape(&x.parent.currency),
            case.receipts
        )
        .unwrap();
        for reason in &case.holds {
            write!(out, "<p>{}</p>", escape(reason)).unwrap();
        }
    }
    out.push_str("</details><footer><small>Confirmation covers signed observations for the cash journal. Review source independence, reporting policy and noncash entries separately.</small></footer></main></html>");
    out
}

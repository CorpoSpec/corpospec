//! Offline views for ownership and adjustment reviews. Source documents,
//! credentials and account references stay in the operator's system.
use super::{escape, grouped, shell, state};
use corpospec_ontology::{adjustments, ownership};
use std::fmt::Write;

fn page(
    title: &str,
    pass: bool,
    book: &str,
    start: &str,
    end: &str,
    currency: &str,
    metrics: &[(&str, i64)],
) -> String {
    let mut out = shell(title);
    write!(out,r#"<header>CorpoSpec &nbsp; / &nbsp; {title} &nbsp; {}<h1>{}</h1><p>{} to {} · {} minor units</p></header><div class="grid">"#,state(pass),escape(book),escape(start),escape(end),escape(currency)).unwrap();
    for &(label, amount) in metrics {
        write!(
            out,
            "<article>{label}<strong>{}</strong></article>",
            grouped(amount)
        )
        .unwrap();
    }
    out.push_str("</div>");
    out
}

fn table(out: &mut String, title: &str, numeric: std::ops::Range<usize>, headers: &[&str]) {
    write!(out,r#"<section><h2>{title}</h2><div class="scroll" tabindex="0" role="region" aria-label="{title}"><table><thead><tr>"#).unwrap();
    for (i, h) in headers.iter().enumerate() {
        let class = if numeric.contains(&i) {
            r#" class="numeric""#
        } else {
            ""
        };
        write!(out, r#"<th scope="col"{class}>{h}</th>"#).unwrap();
    }
    out.push_str("</tr></thead><tbody>");
}
fn numbers(out: &mut String, values: &[i64]) {
    for &v in values {
        write!(out, r#"<td class="numeric">{}</td>"#, grouped(v)).unwrap();
    }
}
const END: &str = "</tbody></table></div></section>";
fn finish(mut out: String, postings: usize) -> String {
    write!(out,"<footer><small>{postings} cash movements. Review the accounting assumptions separately. Export expected cash with <code>--events</code> after a pass and verify it with independent sources.</small></footer></main></html>").unwrap();
    out
}
pub fn ownership(r: &ownership::Report) -> String {
    use ownership::Method::*;
    let s = &r.statements;
    let mut out = page(
        "Ownership",
        r.passed,
        &r.id,
        &r.start,
        &r.end,
        &r.currency,
        &[
            ("Net income", s.net_income),
            ("Parent", s.parent_income),
            ("Non-controlling", s.nci_income),
            ("Goodwill", s.goodwill),
        ],
    );
    for d in &r.differences {
        write!(out, "<article>{} {}</article>", state(false), escape(d)).unwrap();
    }
    table(
        &mut out,
        "Who participates in income?",
        4..6,
        &[
            "Entity",
            "Method",
            "Group votes",
            "Parent fraction",
            "Parent income",
            "Non-controlling income",
        ],
    );
    for e in &r.entities {
        let method = match e.method {
            Parent => "Parent",
            Subsidiary => "Subsidiary",
            Associate => "Associate",
            JointVenture => "Joint venture",
        };
        write!(out,r#"<tr><th scope="row">{}</th><td>{method}</td><td>{:.2}%<progress aria-label="Group votes" max="10000" value="{}"></progress></td><td>{}</td>"#,escape(&e.entity),f64::from(e.voting_bps)/100.0,e.voting_bps,escape(&e.parent_economic_fraction)).unwrap();
        numbers(&mut out, &[e.parent_income, e.nci_income]);
        out.push_str("</tr>");
    }
    out.push_str(END);
    table(
        &mut out,
        "Direct interests",
        4..6,
        &[
            "Owner",
            "Investee",
            "Votes",
            "Economic share",
            "Cost",
            "Equity income",
        ],
    );
    for h in &r.interests {
        let i = &h.interest;
        write!(
            out,
            r#"<tr><th scope="row">{}</th><td>{}</td><td>{:.2}%</td><td>{:.2}%</td>"#,
            escape(&i.owner),
            escape(&i.investee),
            f64::from(i.voting_bps) / 100.0,
            f64::from(i.economic_bps) / 100.0
        )
        .unwrap();
        numbers(&mut out, &[i.cost as i64, h.equity_method_income]);
        out.push_str("</tr>");
    }
    out.push_str(END);
    table(
        &mut out,
        "Group balances",
        0..5,
        &[
            "Assets",
            "Liabilities",
            "Parent equity",
            "Non-controlling equity",
            "Difference",
        ],
    );
    out.push_str("<tr>");
    numbers(
        &mut out,
        &[
            s.assets,
            s.liabilities,
            s.parent_equity,
            s.nci_equity,
            s.difference,
        ],
    );
    out.push_str("</tr>");
    out.push_str(END);
    finish(out, r.postings.len())
}

pub fn adjustments(r: &adjustments::Report) -> String {
    let a = &r.after;
    let s = &a.statements;
    let b = &r.before.statements;
    let mut out = page(
        "Adjustments",
        r.passed,
        &a.id,
        &a.start,
        &a.end,
        &a.reporting_currency,
        &[
            ("Unadjusted income", b.net_income),
            ("Adjusted income", s.net_income),
            ("Cash before", b.cash),
            ("Cash after", s.cash),
        ],
    );
    for (label, report) in [("Before", &r.before), ("After", a)] {
        for d in &report.differences {
            write!(
                out,
                "<article>{} {label} · {}</article>",
                state(false),
                escape(&d.to_string())
            )
            .unwrap();
        }
    }
    table(
        &mut out,
        "Group statements",
        1..3,
        &["Line", "Before", "After"],
    );
    for (name, x, y) in [
        ("Revenue", b.revenue, s.revenue),
        ("Expenses", b.expenses, s.expenses),
        ("Income", b.net_income, s.net_income),
        ("Assets", b.assets, s.assets),
        ("Liabilities", b.liabilities, s.liabilities),
        ("Equity", b.equity, s.equity),
    ] {
        write!(out, r#"<tr><th scope="row">{name}</th>"#).unwrap();
        numbers(&mut out, &[x, y]);
        out.push_str("</tr>");
    }
    out.push_str(END);
    table(
        &mut out,
        "Adjusting entries in local minor units",
        2..4,
        &[
            "Rule / entity",
            "Account",
            "Before",
            "After",
            "Journal · debit positive",
            "Proposed reversal",
        ],
    );
    for x in &r.schedules {
        write!(
            out,
            r#"<tr><th scope="row">{}<br>{}</th><td>{}<br>{}</td>"#,
            escape(&x.rule.id),
            escape(&x.rule.entity),
            escape(&x.rule.balance),
            escape(&x.currency)
        )
        .unwrap();
        numbers(&mut out, &[x.before, x.after]);
        out.push_str("<td>");
        if let Some(j) = &x.journal {
            for l in &j.lines {
                write!(out, "{} {}<br>", escape(&l.account), grouped(l.amount)).unwrap();
            }
        } else {
            out.push_str("No entry");
        }
        write!(
            out,
            "</td><td>{}</td></tr>",
            x.reversal
                .as_ref()
                .map_or_else(|| "—".to_owned(), |v| escape(&v.date))
        )
        .unwrap();
    }
    out.push_str(END);
    finish(out, a.postings.len())
}

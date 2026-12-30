#import "../theme.typ": *
#import "../statement.typ": *

#let render-executive-summary() = {
  let gov = data.at("governance", default: (:))
  let decisions = gov.at("decisions", default: ())
  let okrs = gov.at("okrs", default: ())
  let results = okrs.map(o => o.objectives.map(obj => obj.key_results)).flatten()
  let measured = results.map(kr-progress).filter(p => p != none)
  let accepted = decisions.filter(d => d.frontmatter.status == "accepted")
  let tally(known, total) = if total > 0 { str(known) + " of " + str(total) } else { "—" }
  section-heading("Executive Summary")
  grid(
    columns: (1fr, 1fr, 1fr),
    column-gutter: 8pt,
    kpi-card("Statements", str(actuals.len()), subtitle: "Primary entity actuals"),
    kpi-card("Accepted decisions", tally(accepted.len(), decisions.len()), subtitle: "Decision records"),
    kpi-card("Targets met", tally(measured.filter(p => p >= 1).len(), measured.len()), subtitle: "With a distinct baseline"),
  )
  if results.len() > measured.len() {
    text(size: 9pt, "Results excluded for lack of a distinct baseline — " + str(results.len() - measured.len()) + ".")
  }
  if data.at("report_config", default: (:)).at("period", default: none) != none {
    v(4pt)
    text(size: 9pt, fill: rgb(color-graphite), "Statements cover complete periods. Objectives include overlapping periods and show their latest recorded values.")
  }
}

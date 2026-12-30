// Decisions Made — compact BDR summary table
#import "../theme.typ": *

#let render-decisions-made() = {
  let gov = data.at("governance", default: (:))
  let decisions = gov.at("decisions", default: ())

  section-heading("Decision Records")

  if decisions.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No decisions recorded.")
    return
  }

  table(
    columns: (58pt, 1fr, auto, auto, auto),
    inset: 6pt,
    stroke: 0.5pt + rgb(color-mist),
    fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
    table.header(
      text(weight: 600, size: 8pt, "ID"),
      text(weight: 600, size: 8pt, "TITLE"),
      text(weight: 600, size: 8pt, "DATE"),
      text(weight: 600, size: 8pt, "RISK"),
      text(weight: 600, size: 8pt, "STATUS"),
    ),
    ..for bdr in decisions {
      let fm = bdr.at("frontmatter", default: (:))
      let id-short = {
        let slug = fm.id.split("/").last()
        if slug.match(regex("^[0-9]+-")) != none { slug.split("-").first() } else { slug }
      }
      (
        text(size: 8pt, font: font-mono, id-short),
        text(size: 9pt, fm.at("title", default: bdr.title)),
        text(size: 9pt, fm.at("date", default: "")),
        risk-badge(fm.at("risk_level", default: "")),
        status-badge(fm.at("status", default: "")),
      )
    }
  )
}

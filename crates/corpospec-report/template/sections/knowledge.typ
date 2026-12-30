// Knowledge.
//
// Surfaces long-lived institutional artefacts (architecture overviews,
// post-mortems, training notes) plus recorded meeting decisions.
#import "../theme.typ": *

#let render-knowledge() = {
  let knowledge = data.at("knowledge", default: (:))
  let artefacts = knowledge.at("artefacts", default: ())
  let meetings = knowledge.at("meetings", default: ())

  if artefacts.len() == 0 and meetings.len() == 0 { return }

  section-heading("Knowledge")

  if artefacts.len() > 0 {
    subsection-heading("Institutional Artefacts")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "TITLE"),
        text(weight: 600, size: 8pt, "KIND"),
        text(weight: 600, size: 8pt, "OWNER"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for a in artefacts {
        (
          text(size: 9pt, a.at("title", default: a.at("id", default: ""))),
          text(size: 8pt, a.at("kind", default: "")),
          text(size: 8pt, font: font-mono, a.at("owner", default: "")),
          status-badge(a.at("status", default: "")),
        )
      }
    )
  }

  if meetings.len() > 0 {
    v(12pt)
    subsection-heading("Meeting Records")
    table(
      columns: (auto, 1fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "DATE"),
        text(weight: 600, size: 8pt, "TITLE"),
        text(weight: 600, size: 8pt, "KIND"),
        text(weight: 600, size: 8pt, "CHAIR"),
      ),
      ..for m in meetings {
        (
          text(size: 8pt, m.at("held_on", default: "")),
          text(size: 9pt, m.at("title", default: m.at("id", default: ""))),
          text(size: 8pt, m.at("kind", default: "")),
          text(size: 8pt, font: font-mono, m.at("chair", default: "")),
        )
      }
    )
  }
}

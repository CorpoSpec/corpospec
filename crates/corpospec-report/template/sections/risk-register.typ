// Risk Register — standalone risk table extracted from governance
#import "../theme.typ": *

#let render-risk-register() = {
  let gov = data.at("governance", default: (:))
  let risk-reg = gov.at("risk_register", default: none)

  section-heading("Risk Register")

  if risk-reg == none {
    text(size: 10pt, fill: rgb(color-graphite), "No risk register available.")
    return
  }

  let risks = risk-reg.at("risks", default: ())
  if risks.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No risks documented.")
    return
  }

  if risk-reg.at("as_of", default: none) != none {
    text(size: 8pt, fill: rgb(color-graphite), "As of " + str(risk-reg.at("as_of", default: "")))
    v(4pt)
  }

  table(
    columns: (auto, 1fr, auto, auto, auto, 2fr),
    inset: 6pt,
    stroke: 0.5pt + rgb(color-mist),
    fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
    table.header(
      text(weight: 600, size: 7pt, "ID"),
      text(weight: 600, size: 7pt, "NAME"),
      text(weight: 600, size: 7pt, "LIKELIHOOD"),
      text(weight: 600, size: 7pt, "IMPACT"),
      text(weight: 600, size: 7pt, "STATUS"),
      text(weight: 600, size: 7pt, "MITIGATION"),
    ),
    ..for risk in risks {
      (
        text(size: 8pt, font: font-mono, risk.at("id", default: "")),
        text(size: 8pt, weight: 500, risk.at("name", default: "")),
        status-badge(risk.at("likelihood", default: "")),
        risk-badge(risk.at("impact", default: "")),
        status-badge(risk.at("status", default: "")),
        text(size: 7pt, str(risk.at("mitigation", default: "--"))),
      )
    }
  )
}

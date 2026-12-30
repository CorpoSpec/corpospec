// Sustainability.
//
// Surfaces emissions inventories, CSRD/SBTi sustainability disclosures,
// and CSDDD/LkSG supply-chain due-diligence evidence.
#import "../theme.typ": *

#let render-sustainability() = {
  let s = data.at("sustainability", default: (:))
  let inventories = s.at("emissions_inventories", default: ())
  let disclosures = s.at("disclosures", default: ())
  let dd = s.at("supply_chain_due_diligence", default: ())

  if inventories.len() == 0 and disclosures.len() == 0 and dd.len() == 0 { return }

  section-heading("Sustainability")

  if inventories.len() > 0 {
    subsection-heading("Emissions Inventories")
    for inv in inventories {
      anchor(inv.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600,
            (inv.at("reporting_period", default: "") + " inventory")),
          status-badge(inv.at("status", default: "")))
        if inv.at("methodology", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Methodology: " + str(inv.at("methodology", default: "")))
        }
        let scopes = inv.at("scopes", default: ())
        if scopes.len() > 0 {
          v(4pt)
          for sc in scopes {
            text(size: 8pt, sym.bullet + " ")
            text(size: 8pt, weight: 500, str(sc.at("scope", default: "")))
            text(size: 8pt, ": ")
            text(size: 9pt, font: font-mono, str(sc.at("emissions_t_co2e", default: "")) + " tCO\u{2082}e")
            linebreak()
          }
        }
      })
    }
  }

  if disclosures.len() > 0 {
    v(12pt)
    subsection-heading("Sustainability Disclosures")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "FRAMEWORK"),
        text(weight: 600, size: 8pt, "PERIOD"),
        text(weight: 600, size: 8pt, "ASSURANCE"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for d in disclosures {
        (
          text(size: 9pt, d.at("framework", default: "")),
          text(size: 8pt, d.at("reporting_period", default: "")),
          text(size: 8pt, d.at("assurance_level", default: "")),
          status-badge(d.at("status", default: "")),
        )
      }
    )
  }

  if dd.len() > 0 {
    v(12pt)
    subsection-heading("Supply-Chain Due Diligence")
    for entry in dd {
      anchor(entry.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        text(size: 10pt, weight: 600, entry.at("title", default: entry.at("id", default: "")))
        if entry.at("framework", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Framework: " + str(entry.at("framework", default: "")))
        }
        if entry.at("assessment_date", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Assessed: " + str(entry.at("assessment_date", default: "")))
        }
      })
    }
  }
}

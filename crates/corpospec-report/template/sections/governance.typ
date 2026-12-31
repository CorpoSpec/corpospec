// Governance section — BDRs, OKRs, Board
#import "../theme.typ": *
#import "okr-progress.typ": render-objectives

#let render-governance() = {
  let gov = data.at("governance", default: (:))
  let decisions = gov.at("decisions", default: ())
  let okrs = gov.at("okrs", default: ())
  let board = gov.at("board", default: none)

  if gov.values().all(value => value == ()) { return }
  section-heading("Governance")

  // --- Board ---
  if board != none {
    subsection-heading("Board of Directors")
    if board.at("name", default: none) != none {
      text(size: 9pt, fill: rgb(color-graphite), board.at("name", default: ""))
      v(4pt)
    }
    if board.at("as_of", default: none) != none {
      text(size: 8pt, fill: rgb(color-graphite), "As of " + board.at("as_of", default: ""))
      v(4pt)
    }

    let members = board.at("members", default: ())
    if members.len() > 0 {
      table(
        columns: (1fr, auto, auto, auto, auto),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "PERSON"),
          text(weight: 600, size: 8pt, "ROLE"),
          text(weight: 600, size: 8pt, "APPOINTED"),
          text(weight: 600, size: 8pt, "TERM"),
          text(weight: 600, size: 8pt, "COMMITTEES"),
        ),
        ..for m in members {
          (
            pathref(m.at("person", default: "")),
            text(size: 9pt, m.at("role", default: "")),
            text(size: 9pt, m.at("appointed", default: "")),
            text(size: 9pt, {
              let t = str(m.at("term", default: "--"))
              let ted = m.at("term_end_date", default: none)
              if ted != none [#t (ends #ted)] else [#t]
            }),
            text(size: 9pt, m.at("committees", default: ()).join(", ")),
          )
        }
      )
    }
    v(12pt)
  }

  // --- OKRs ---
  if okrs.len() > 0 {
    subsection-heading("Objectives & Key Results")

    render-objectives(okrs)
  }

  // --- Resolutions ---
  let resolutions = gov.at("resolutions", default: ())
  if resolutions.len() > 0 {
    subsection-heading("Corporate Resolutions")

    for res in resolutions {
      anchor(res.at("id", default: ""))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          // Header
          grid(
            columns: (1fr, auto, auto),
            column-gutter: 8pt,
            text(size: 10pt, weight: 600, res.at("id", default: "")),
            text(size: 9pt, fill: rgb(color-graphite), res.at("date", default: "")),
            box(
              inset: (x: 6pt, y: 2pt),
              radius: 3pt,
              fill: rgb(color-cyan).lighten(85%),
              text(size: 8pt, weight: 600, fill: rgb(color-cyan).darken(20%), upper(str(res.at("procedure", default: ""))))
            ),
          )

          v(4pt)

          // Entity link
          text(size: 8pt, fill: rgb(color-graphite), "Entity: ")
          pathref(str(res.at("entity", default: "")))

          // Legal basis
          if res.at("legal_basis", default: none) != none {
            h(12pt)
            text(size: 8pt, fill: rgb(color-graphite), "Legal basis: " + str(res.at("legal_basis", default: "")))
          }

          // Retention
          if res.at("retention_years", default: none) != none {
            h(12pt)
            text(size: 8pt, fill: rgb(color-graphite), "Retention: " + str(res.at("retention_years", default: "")) + " years")
          }

          // Decision makers — linked
          let makers = res.at("decision_makers", default: ())
          if makers.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Decision makers: ")
            for (j, m) in makers.enumerate() {
              if j > 0 { text(size: 8pt, ", ") }
              pathref(str(m))
            }
          }

          // Items
          let items = res.at("items", default: ())
          if items.len() > 0 {
            v(6pt)
            table(
              columns: (auto, 1fr, auto, 1fr),
              inset: 6pt,
              stroke: 0.5pt + rgb(color-mist),
              fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
              table.header(
                text(weight: 600, size: 7pt, "#"),
                text(weight: 600, size: 7pt, "SUBJECT"),
                text(weight: 600, size: 7pt, "OUTCOME"),
                text(weight: 600, size: 7pt, "NOTES"),
              ),
              ..for item in items {
                (
                  text(size: 8pt, str(item.at("number", default: ""))),
                  text(size: 8pt, item.at("subject", default: "")),
                  status-badge(item.at("outcome", default: "")),
                  {
                    if item.at("notes", default: none) != none {
                      text(size: 7pt, fill: rgb(color-graphite), str(item.at("notes", default: "")))
                    }
                    if item.at("related_contract", default: none) != none {
                      if item.at("notes", default: none) != none { linebreak() }
                      pathref(str(item.at("related_contract", default: "")))
                    }
                  },
                )
              }
            )
          }

          // Related decisions — linked
          let rel-d = res.at("related_decisions", default: ())
          if rel-d.len() > 0 {
            v(4pt)
            text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
            for (j, r) in rel-d.enumerate() {
              if j > 0 { text(size: 8pt, ", ") }
              pathref(str(r))
            }
          }

          // Related contracts — linked
          let rel-c = res.at("related_contracts", default: ())
          if rel-c.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Related contracts: ")
            for (j, r) in rel-c.enumerate() {
              if j > 0 { text(size: 8pt, ", ") }
              pathref(str(r))
            }
          }
        }
      )
    }
    v(12pt)
  }

  // --- Risk Register ---
  let risk-reg = gov.at("risk_register", default: none)
  if risk-reg != none {
    let risks = risk-reg.at("risks", default: ())
    if risks.len() > 0 {
      subsection-heading("Risk Register")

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
      v(12pt)
    }
  }

  // --- BDRs (Business Decision Records) ---
  if decisions.len() > 0 {
    // Render BDR summary table on a landscape page for better fit
    page(flipped: true, margin: (top: 72pt, bottom: 64pt, left: 56pt, right: 56pt))[
      #subsection-heading("Business Decision Records")

      #table(
        columns: (auto, 1fr, auto, auto, auto),
        inset: 8pt,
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
            let parts = fm.at("id", default: "").split("/")
            parts.last()
          }
          (
            text(size: 8pt, font: font-mono, id-short),
            text(size: 9pt, bdr.at("title", default: "")),
            text(size: 9pt, fm.at("date", default: "")),
            risk-badge(fm.at("risk_level", default: "")),
            status-badge(fm.at("status", default: "")),
          )
        }
      )
    ]

    // Compact BDR detail cards — 2 per row for space efficiency
    // Filter out BDRs with empty titles
    let valid-decisions = decisions.filter(bdr => {
      let title = bdr.at("title", default: "")
      title != "" and title != none
    })

    // Render in a flowing list of compact cards
    for bdr in valid-decisions {
      let fm = bdr.at("frontmatter", default: (:))
      anchor(fm.at("id", default: ""))

      block(
        width: 100%,
        inset: 8pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 5pt,
        breakable: true,
        {
          // Header: title + badges
          grid(
            columns: (1fr, auto, auto),
            column-gutter: 6pt,
            text(size: 9pt, weight: 600, bdr.at("title", default: fm.at("id", default: ""))),
            risk-badge(fm.at("risk_level", default: "")),
            status-badge(fm.at("status", default: "")),
          )

          v(3pt)

          // Single-line metadata
          let meta = ()
          meta.push("Date: " + fm.at("date", default: "--"))
          let pillars = fm.at("pillars", default: ())
          if type(pillars) == array and pillars.len() > 0 {
            meta.push("Pillars: " + pillars.join(", "))
          }
          if fm.at("last_updated", default: none) != none {
            meta.push("Revised: " + str(fm.at("last_updated", default: "")))
          }
          if fm.at("review_date", default: none) != none {
            meta.push("Review: " + str(fm.at("review_date", default: "")))
          }
          text(size: 7pt, fill: rgb(color-graphite), meta.join(" | "))

          // Decision makers on same line
          let makers = fm.at("decision_makers", default: ())
          if makers.len() > 0 {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Decision makers: ")
            for (j, m) in makers.enumerate() {
              if j > 0 { text(size: 7pt, ", ") }
              pathref(str(m))
            }
          }

          // Consulted and informed (inline if present)
          let consulted = fm.at("consulted", default: ())
          if consulted.len() > 0 {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Consulted: ")
            for (j, c) in consulted.enumerate() {
              if j > 0 { text(size: 7pt, ", ") }
              pathref(str(c))
            }
          }
          let informed = fm.at("informed", default: ())
          if informed.len() > 0 {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Informed: ")
            for (j, inf) in informed.enumerate() {
              if j > 0 { text(size: 7pt, ", ") }
              pathref(str(inf))
            }
          }

          // Financial impact (inline)
          let impact = fm.at("financial_impact", default: none)
          if impact != none {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Financial impact: ")
            text(size: 8pt,
              fmt-currency(impact.at("estimated_cost", default: 0), currency: impact.at("currency", default: entity-currency))
              + if impact.at("recurring", default: false) { " (recurring)" } else { " (one-time)" }
            )
          }

          // Supersedes & Related — compact
          let supersedes = fm.at("supersedes", default: ())
          if type(supersedes) == array and supersedes.len() > 0 {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Supersedes: ")
            for (j, sup) in supersedes.enumerate() {
              if j > 0 { text(size: 7pt, ", ") }
              pathref(str(sup))
            }
          } else if supersedes != none and type(supersedes) == str and supersedes != "" {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Supersedes: ")
            pathref(str(supersedes))
          }

          let related = fm.at("related", default: ())
          if type(related) == array and related.len() > 0 {
            linebreak()
            text(size: 7pt, fill: rgb(color-graphite), "Related: ")
            for (j, rel) in related.enumerate() {
              if j > 0 { text(size: 7pt, ", ") }
              pathref(str(rel))
            }
          }
        }
      )
    }
  }
}

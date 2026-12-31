// Integrations section
#import "../theme.typ": *

#let render-integrations() = {
  let integrations = data.at("integrations", default: ())
  if integrations.len() == 0 { return }

  section-heading("Integrations")

  // Summary table
  table(
    columns: (1fr, auto, auto, auto, auto),
    inset: 8pt,
    stroke: 0.5pt + rgb(color-mist),
    fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
    table.header(
      text(weight: 600, size: 8pt, "NAME"),
      text(weight: 600, size: 8pt, "SYSTEM"),
      text(weight: 600, size: 8pt, "TYPE"),
      text(weight: 600, size: 8pt, "AUTH"),
      text(weight: 600, size: 8pt, "STATUS"),
    ),
    ..for integ in integrations {
      let port = integ.at("input_port", default: none)
      let auth = if port != none { port.at("authentication", default: "--") } else { "--" }
      (
        text(size: 9pt, integ.at("name", default: "")),
        text(size: 9pt, integ.at("system", default: "")),
        text(size: 9pt, integ.at("type", default: "")),
        text(size: 9pt, str(auth)),
        status-badge(integ.at("status", default: "")),
      )
    }
  )

  v(8pt)

  // Detailed cards
  for integ in integrations {
    anchor(integ.at("id", default: ""))

    block(
      width: 100%,
      inset: 10pt,
      radius: 4pt,
      stroke: 0.5pt + rgb(color-mist),
      below: 8pt,
      {
        grid(
          columns: (1fr, auto),
          {
            text(size: 10pt, weight: 600, integ.at("name", default: ""))
            h(8pt)
            text(size: 9pt, fill: rgb(color-graphite), integ.at("system", default: "") + " (" + integ.at("type", default: "") + ")")
          },
          status-badge(integ.at("status", default: "")),
        )

        // Input port
        let port = integ.at("input_port", default: none)
        if port != none {
          v(6pt)
          text(size: 9pt, weight: 500, "Input Port: ")
          text(size: 9pt, port.at("name", default: ""))
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite),
            "Protocol: " + port.at("protocols", default: ((kind: "unspecified"),)).map(p => p.at("name", default: p.kind)).join(", ")
            + " | Auth: " + port.at("authentication", default: ""))
          if port.at("endpoint", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), " | Endpoint: " + str(port.at("endpoint", default: "")))
          }
          if port.at("version", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), " | Version: " + str(port.at("version", default: "")))
          }
        }

        // Data contract
        let contract = integ.at("data_contract", default: none)
        if contract != none {
          v(6pt)
          text(size: 9pt, weight: 500, "Data Contract")
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Owner: ")
          pathref(str(contract.at("owner", default: "")))

          // Freshness
          let fresh = contract.at("freshness", default: (:))
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite),
            "Schedule: " + fresh.at("schedule", default: "")
            + " | Max staleness: " + str(fresh.at("max_staleness_minutes", default: 0)) + " min")

          // Schema fields
          let schema = contract.at("schema", default: (:))
          let fields = schema.at("fields", default: ())
          if fields.len() > 0 {
            v(4pt)
            text(size: 8pt, weight: 500, "Schema Fields:")
            v(2pt)
            table(
              columns: (1fr, auto, auto, auto),
              inset: 4pt,
              stroke: 0.5pt + rgb(color-mist),
              fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
              table.header(
                text(weight: 600, size: 7pt, "FIELD"),
                text(weight: 600, size: 7pt, "TYPE"),
                text(weight: 600, size: 7pt, "REQUIRED"),
                text(weight: 600, size: 7pt, "ENUM"),
              ),
              ..for f in fields {
                (
                  text(size: 7pt, font: font-mono, f.at("name", default: "")),
                  text(size: 7pt, f.at("type", default: "")),
                  text(size: 7pt, to-str(f.at("required", default: false))),
                  text(size: 7pt, f.at("enum", default: ()).join(", ")),
                )
              }
            )
          }

          // Quality
          let quality = contract.at("quality", default: none)
          if quality != none {
            v(4pt)
            if quality.at("completeness", default: none) != none {
              text(size: 8pt, "Completeness: " + str(quality.at("completeness", default: 0)) + "%")
              h(8pt)
            }
            let uniq = quality.at("uniqueness", default: ())
            if uniq.len() > 0 {
              text(size: 8pt, "Unique on: " + uniq.join(", "))
            }
          }

          // SLA
          let sla = contract.at("sla", default: none)
          if sla != none {
            v(2pt)
            if sla.at("availability", default: none) != none {
              text(size: 8pt, "SLA: " + str(sla.at("availability", default: 0)) + "% availability")
            }
            if sla.at("support_response_hours", default: none) != none {
              text(size: 8pt, " | Support response: " + str(sla.at("support_response_hours", default: 0)) + "h")
            }
          }
        }

        // Pipeline
        let pipeline = integ.at("pipeline", default: none)
        if pipeline != none {
          v(6pt)
          text(size: 9pt, weight: 500, "Pipeline")
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Date field: ")
          text(size: 9pt, font: font-mono, pipeline.at("date_field", default: ""))

          let mappings = pipeline.at("mappings", default: ())
          if mappings.len() > 0 {
            v(4pt)
            table(
              columns: (1fr, 1fr, auto, auto, auto),
              inset: 4pt,
              stroke: 0.5pt + rgb(color-mist),
              fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
              table.header(
                text(weight: 600, size: 7pt, "SOURCE"),
                text(weight: 600, size: 7pt, "TARGET"),
                text(weight: 600, size: 7pt, "AGGREGATION"),
                text(weight: 600, size: 7pt, "BREAKDOWN"),
                text(weight: 600, size: 7pt, "DENOMINATOR"),
              ),
              ..for m in mappings {
                (
                  text(size: 7pt, font: font-mono, m.at("source_field", default: "")),
                  text(size: 7pt, { pathref(str(m.at("target", default: ""))) }),
                  text(size: 7pt, m.at("aggregation", default: "")),
                  text(size: 7pt, str(m.at("breakdown_by", default: "--"))),
                  text(size: 7pt, str(m.at("denominator_field", default: "--"))),
                )
              }
            )
          }
        }

        // Outputs — linked
        let outputs = integ.at("outputs", default: ())
        if outputs.len() > 0 {
          v(4pt)
          text(size: 8pt, fill: rgb(color-graphite), "Outputs: ")
          for (j, o) in outputs.enumerate() {
            if j > 0 { text(size: 8pt, ", ") }
            pathref(str(o))
          }
        }

        // Related decisions — linked
        let rel = integ.at("related_decisions", default: ())
        if rel.len() > 0 {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
          for (j, r) in rel.enumerate() {
            if j > 0 { text(size: 8pt, ", ") }
            pathref(str(r))
          }
        }
      }
    )
  }
}

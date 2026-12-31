// Metrics & KPI section
#import "../theme.typ": *

#let render-metrics() = {
  let metrics = data.at("metrics", default: ())
  let cohorts = data.at("cohorts", default: ())
  if metrics.len() == 0 and cohorts.len() == 0 { return }

  section-heading("Metrics & KPIs")

  if metrics.len() > 0 { metric-table() }

  // Cohort retention analysis
  if cohorts.len() > 0 {
    subsection-heading("Cohort Retention")
    text(size: 9pt, fill: rgb(color-graphite),
      "Rates use the original group size. Month offsets start on the acquisition date. Missing offsets have no observation.")
    v(6pt)

    for cohort in cohorts {
      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          text(size: 10pt, weight: 600, cohort.at("name", default: ""))
          h(8pt)
          text(size: 9pt, fill: rgb(color-graphite), "Acquired " + str(cohort.at("period")))
          h(8pt)
          text(size: 9pt, fill: rgb(color-graphite), "Size: " + str(cohort.at("size", default: 0)))

          let retention = cohort.at("retention", default: ())
          if retention.len() > 0 {
            v(6pt)
            table(
              columns: (1fr, 1fr, 1fr),
              align: (left, right, right),
              inset: 4pt,
              stroke: 0.5pt + rgb(color-mist),
              fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
              table.header(
                text(weight: 600, size: 7pt, "MONTH OFFSET"),
                text(weight: 600, size: 7pt, "RETAINED"),
                text(weight: 600, size: 7pt, "RATE"),
              ),
              ..for p in retention {
                (
                  text(size: 8pt, str(p.at("period_offset", default: 0))),
                  text(size: 8pt, str(p.at("retained", default: 0))),
                  text(size: 8pt, str(calc.round(p.at("retention_rate") * 100, digits: 7)) + "%"),
                )
              }
            )
          }
        }
      )
    }
    v(8pt)
  }

  if metrics.len() > 0 { subsection-heading("Metric Definitions") }
  for metric in metrics {
    anchor(metric.at("id", default: ""))

    block(
      width: 100%,
      inset: 10pt,
      radius: 4pt,
      stroke: 0.5pt + rgb(color-mist),
      below: 8pt,
      {
        // Header
        grid(
          columns: (1fr, auto),
          {
            text(size: 10pt, weight: 600, metric.at("name", default: ""))
            if metric.at("abbreviation", default: none) != none {
              h(6pt)
              text(size: 9pt, fill: rgb(color-graphite), "(" + metric.at("abbreviation", default: "") + ")")
            }
          },
          {
            let dir = metric.at("direction", default: "")
            let dir-color = if dir == "up" { color-success } else if dir == "down" { color-error } else { color-graphite }
            box(
              inset: (x: 6pt, y: 2pt),
              radius: 3pt,
              fill: rgb(dir-color).lighten(85%),
              text(size: 8pt, weight: 600, fill: rgb(dir-color), upper(dir)),
            )
          },
        )

        v(4pt)
        text(size: 9pt, fill: rgb(color-steel), metric.at("description", default: ""))

        v(4pt)
        // Metadata row
        grid(
          columns: (auto, auto, auto),
          column-gutter: 16pt,
          {
            text(size: 8pt, fill: rgb(color-graphite), "Unit: ")
            text(size: 9pt, metric.at("unit", default: ""))
          },
          {
            text(size: 8pt, fill: rgb(color-graphite), "Frequency: ")
            text(size: 9pt, metric.at("frequency", default: ""))
          },
          if metric.at("formula", default: none) != none {
            text(size: 7.5pt, fill: rgb(color-graphite), "Formula: ")
            text(size: 7.5pt, font: font-mono, metric.at("formula", default: ""))
          },
        )

        if metric.at("calculation", default: none) != none {
          text(size: 8pt, "Calculation: " + metric.at("calculation").replace("_", " "))
        }

        // Source
        let source = metric.at("source", default: none)
        if source != none {
          v(4pt)
          if source.at("system", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), "Source system: ")
            text(size: 9pt, str(source.at("system", default: "")))
          }
          if source.at("query", default: none) != none {
            h(12pt)
            text(size: 8pt, fill: rgb(color-graphite), "Query: ")
            text(size: 9pt, font: font-mono, str(source.at("query", default: "")))
          }
          if source.at("integration", default: none) != none {
            h(12pt)
            text(size: 8pt, fill: rgb(color-graphite), "Integration: ")
            pathref(str(source.at("integration", default: "")))
          }
        }

        // Related metrics — linked
        let related = metric.at("related_metrics", default: ())
        if related.len() > 0 {
          v(4pt)
          text(size: 8pt, fill: rgb(color-graphite), "Related: ")
          for (j, r) in related.enumerate() {
            if j > 0 { text(size: 8pt, ", ") }
            pathref(str(r))
          }
        }

        // Tags
        let tags = metric.at("tags", default: ())
        if tags.len() > 0 {
          v(4pt)
          for tag in tags {
            box(
              inset: (x: 6pt, y: 2pt),
              radius: 3pt,
              fill: rgb(color-ghost),
              text(size: 7pt, fill: rgb(color-graphite), str(tag)),
            )
            h(4pt)
          }
        }

        // Standard mappings
        if metric.at("iso_30414_mapping", default: none) != none {
          v(4pt)
          text(size: 8pt, fill: rgb(color-graphite), "ISO 30414: ")
          text(size: 8pt, font: font-mono, metric.at("iso_30414_mapping", default: ""))
        }
        if metric.at("xbrl_mapping", default: none) != none {
          h(12pt)
          text(size: 8pt, fill: rgb(color-graphite), "XBRL: ")
          text(size: 8pt, font: font-mono, metric.at("xbrl_mapping", default: ""))
        }
      }
    )
  }
}

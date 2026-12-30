// Key Metrics — metric definitions with current values
#import "../theme.typ": *

#let render-key-metrics() = {
  let metrics = data.at("metrics", default: ())

  section-heading("Key Metrics")

  if metrics.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No metric definitions available.")
    return
  }

  table(
    columns: (1fr, auto, auto, auto),
    inset: 8pt,
    stroke: 0.5pt + rgb(color-mist),
    fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
    table.header(
      text(weight: 600, size: 8pt, "METRIC"),
      text(weight: 600, size: 8pt, "CURRENT"),
      text(weight: 600, size: 8pt, "TARGET"),
      text(weight: 600, size: 8pt, "UNIT"),
    ),
    ..for m in metrics {
      let snapshots = m.at("snapshots", default: ())
      let current = if snapshots.len() > 0 {
        str(snapshots.last().at("value", default: "--"))
      } else { "--" }
      let target = str(m.at("target", default: "--"))
      (
        {
          text(size: 9pt, weight: 500, m.at("name", default: ""))
          if m.at("description", default: none) != none {
            linebreak()
            text(size: 8pt, fill: rgb(color-graphite), str(m.at("description", default: "")))
          }
        },
        text(size: 9pt, font: font-mono, current),
        text(size: 9pt, font: font-mono, target),
        text(size: 9pt, m.at("unit", default: "")),
      )
    }
  )
}

#import "../theme.typ": *

#let render-key-metrics() = {
  if data.at("metrics", default: ()).len() == 0 { return }
  section-heading("Key Metrics")
  metric-table()
}

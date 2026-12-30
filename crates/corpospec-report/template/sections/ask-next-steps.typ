// Ask / Next Steps — upcoming milestones from OKR targets
#import "../theme.typ": *

#let render-ask-next-steps() = {
  let gov = data.at("governance", default: (:))
  let okrs = gov.at("okrs", default: ())

  section-heading("Ask / Next Steps")

  // Collect upcoming targets from key results
  subsection-heading("Upcoming Milestones")

  let has-items = false
  for okr in okrs {
    let objectives = okr.at("objectives", default: ())
    for obj in objectives {
      let krs = obj.at("key_results", default: ())
      for kr in krs {
        let current = float(kr.at("current_value", default: 0))
        let target = float(kr.at("target_value", default: 1))
        let pct = if target > 0 { current / target * 100 } else { 0 }
        if pct < 100 {
          has-items = true
          grid(
            columns: (1fr, auto),
            column-gutter: 8pt,
            {
              text(size: 9pt, kr.at("title", default: ""))
              text(size: 8pt, fill: rgb(color-graphite), " (" + obj.at("title", default: "") + ")")
            },
            text(size: 9pt, weight: 600, fill: rgb(color-cyan), str(int(calc.round(pct))) + "% complete"),
          )
          v(4pt)
        }
      }
    }
  }

  if not has-items {
    text(size: 10pt, fill: rgb(color-graphite), "All key results on track.")
  }
}

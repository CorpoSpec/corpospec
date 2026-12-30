#import "../theme.typ": *

#let render-ask-next-steps() = {
  let okrs = data.at("governance", default: (:)).at("okrs", default: ())
  if okrs.len() == 0 { return }
  section-heading("Targets for Review")
  let pending = 0
  for okr in okrs {
    for obj in okr.objectives {
      for kr in obj.key_results {
        let p = kr-progress(kr)
        if p == none or p < 1 {
          pending += 1
          grid(
            columns: (1fr, auto), column-gutter: 8pt,
            {
              text(size: 9pt, kr.title)
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), obj.title + "  /  " + okr.period.at("end", default: okr.period.start))
            },
            text(size: 9pt, weight: 600,
              if p == none { "Check baseline" } else { "Gap  " + fmt-number(calc.round(kr.target_value - kr.current_value, digits: 4)) + " " + kr.unit }),
          )
          v(6pt)
        }
      }
    }
  }
  if pending == 0 { text(size: 9pt, "No outstanding targets in the recorded objectives.") }
}

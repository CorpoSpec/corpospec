// OKR Progress — standalone OKR rendering extracted from governance
#import "../theme.typ": *

#let render-objectives(okrs) = {
  if "period" in data.at("report_config", default: (:)) {
    text(size: 9pt, fill: rgb(color-graphite),
      "Objectives that overlap the selected window show their latest recorded values, which may include later updates.")
    v(6pt)
  }
  for okr in okrs {
    anchor(okr.at("id", default: ""))
    let period = okr.at("period", default: (:))
    let period-label = period.start + if "end" in period { " to " + period.end } else { "" }

    block(
      width: 100%,
      inset: 12pt,
      radius: 4pt,
      stroke: 0.5pt + rgb(color-mist),
      below: 12pt,
      {
        grid(
          columns: (1fr, auto, auto),
          column-gutter: 8pt,
          text(size: 11pt, weight: 600, okr.at("label", default: okr.id)),
          status-badge(okr.at("status", default: "")),
          text(size: 8pt, fill: rgb(color-graphite), period-label),
        )
        v(2pt)
        text(size: 8pt, fill: rgb(color-graphite), "Owner: ")
        pathref(okr.at("owner", default: ""))
        v(8pt)

        let objectives = okr.at("objectives", default: ())
        for (i, obj) in objectives.enumerate() {
          grid(
            columns: (auto, 1fr, auto),
            column-gutter: 8pt,
            text(size: 10pt, weight: 600, fill: rgb(color-cyan), "O" + str(i + 1)),
            text(size: 10pt, weight: 500, obj.at("title", default: "")),
            priority-indicator(obj.at("priority", default: "")),
          )

          if obj.at("description", default: none) != none {
            v(2pt)
            text(size: 9pt, fill: rgb(color-graphite), obj.at("description", default: ""))
          }

          let related = obj.at("related_decisions", default: ())
          if related.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
            for (j, ref) in related.enumerate() {
              if j > 0 { text(size: 8pt, ", ") }
              pathref(str(ref))
            }
          }

          v(4pt)

          let krs = obj.at("key_results", default: ())
          for kr in krs {
            let current = float(kr.at("current_value", default: 0))
            let target = float(kr.at("target_value", default: 1))
            let pct = kr-progress(kr)

            grid(
              columns: (1fr, auto, 60pt),
              column-gutter: 8pt,
              align: (left, right, left),
              {
                text(size: 9pt, kr.at("title", default: ""))
                if kr.at("metric", default: none) != none {
                  h(4pt)
                  pathref(str(kr.at("metric", default: "")))
                }
              },
              text(size: 9pt, weight: 500,
                fmt-number(current) + " / " + fmt-number(target) + " " + kr.at("unit", default: "")),
              text(size: 9pt, weight: 600,
                fill: if pct != none and pct >= 1 { rgb(color-success) } else { rgb(color-graphite) },
                if pct == none { "No range" } else { str(calc.round(100 * pct, digits: 1)) + "%" }),
            )

            if pct != none { progress-bar(calc.max(pct, 0), 1, height: 5pt) }

            if kr.at("confidence", default: none) != none or kr.at("start_value", default: none) != none {
              let parts = ()
              if kr.at("confidence", default: none) != none {
                parts.push("Confidence: " + str(calc.round(float(kr.at("confidence", default: 0)) * 100, digits: 0)) + "%")
              }
              if kr.at("start_value", default: none) != none {
                parts.push("Start: " + str(kr.at("start_value", default: 0)))
              }
              text(size: 8pt, fill: rgb(color-graphite), parts.join(" | "))
            }
            v(4pt)
          }

          if i < objectives.len() - 1 {
            v(4pt)
            line(length: 100%, stroke: 0.25pt + rgb(color-mist))
            v(4pt)
          }
        }
      }
    )
  }
}

#let render-okr-progress() = {
  let gov = data.at("governance", default: (:))
  let okrs = gov.at("okrs", default: ())

  section-heading("OKR Progress")

  if okrs.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No OKRs defined.")
    return
  }

  render-objectives(okrs)
}

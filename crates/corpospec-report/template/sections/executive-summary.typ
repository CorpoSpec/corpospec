// Executive Summary — KPI bullets synthesized from financials + OKRs + BDR count
#import "../theme.typ": *

#let render-executive-summary() = {
  let fin = data.at("financials", default: (:))
  let models = fin.at("models", default: ())
  let gov = data.at("governance", default: (:))
  let decisions = gov.at("decisions", default: ())
  let okrs = gov.at("okrs", default: ())

  section-heading("Executive Summary")

  if models.len() > 0 {
    let latest = models.last()
    let bs = latest.at("balance_sheet", default: (:))
    let cash = float(bs.at("assets", default: (:)).at("cash_and_equivalents", default: 0))
    let currency = latest.at("currency", default: entity-currency)
    let custom = latest.at("custom", default: (:))
    let km = custom.at("key_metrics_projected", default: none)

    let burn-label = "--"
    let runway-label = "--"
    if km != none {
      let br = km.at("burn_rate", default: none)
      if br != none { burn-label = fmt-currency(br.at("average", default: 0), currency: currency) + "/mo" }
      let rw = km.at("runway", default: none)
      if rw != none { runway-label = str(rw.at("at_quarter_end", default: "--")) + " months" }
    }

    // KPI strip
    grid(
      columns: (1fr, 1fr, 1fr, 1fr),
      column-gutter: 8pt,
      kpi-card("Cash Position", fmt-currency(int(cash), currency: currency)),
      kpi-card("Burn Rate", burn-label),
      kpi-card("Runway", runway-label),
      kpi-card("Decisions", str(decisions.len())),
    )
    v(12pt)
  }

  // OKR summary
  if okrs.len() > 0 {
    text(size: 10pt, weight: 500, "Key objectives:")
    v(4pt)
    for okr in okrs {
      let objectives = okr.at("objectives", default: ())
      for obj in objectives {
        let krs = obj.at("key_results", default: ())
        let avg-progress = if krs.len() > 0 {
          let total = krs.fold(0, (acc, kr) => {
            let c = float(kr.at("current_value", default: 0))
            let t = float(kr.at("target_value", default: 1))
            acc + if t > 0 { c / t * 100 } else { 0 }
          })
          total / krs.len()
        } else { 0 }

        text(size: 9pt, sym.bullet + " " + obj.at("title", default: "") + " — ")
        text(size: 9pt, weight: 600, fill: if avg-progress >= 70 { rgb(color-success) } else { rgb(color-cyan) }, str(int(calc.round(avg-progress))) + "%")
        linebreak()
      }
    }
  }

  // BDR count
  if decisions.len() > 0 {
    v(8pt)
    text(size: 9pt, fill: rgb(color-graphite), str(decisions.len()) + " decisions finalized this period.")
  }
}

// Financial Highlights — KPI cards only (cash, burn, runway, net income)
#import "../theme.typ": *

#let render-financial-highlights() = {
  let fin = data.at("financials", default: (:))
  let models = fin.at("models", default: ())

  section-heading("Financial Highlights")

  if models.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No financial data available.")
    return
  }

  let latest = models.last()
  let currency = latest.at("currency", default: entity-currency)
  let bs = latest.at("balance_sheet", default: (:))
  let income = latest.at("income_statement", default: (:))
  let custom = latest.at("custom", default: (:))
  let cash = float(bs.at("assets", default: (:)).at("cash_and_equivalents", default: 0))
  let net = float(income.at("net_income", default: 0))
  let km = custom.at("key_metrics_projected", default: none)

  let burn-label = "--"
  let runway-label = "--"
  if km != none {
    let br = km.at("burn_rate", default: none)
    if br != none { burn-label = fmt-currency(br.at("average", default: 0), currency: currency) + "/mo" }
    let rw = km.at("runway", default: none)
    if rw != none { runway-label = str(rw.at("at_quarter_end", default: "--")) + " months" }
  }

  grid(
    columns: (1fr, 1fr, 1fr, 1fr),
    column-gutter: 8pt,
    kpi-card("Cash Position", fmt-currency(int(cash), currency: currency)),
    kpi-card("Burn Rate", burn-label),
    kpi-card("Runway", runway-label),
    kpi-card("Net Income", fmt-currency(int(net), currency: currency),
      subtitle: if net < 0 { "pre-revenue" } else { none }),
  )
}

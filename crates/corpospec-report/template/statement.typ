// The primary entity's most recent close. A model is an explicit fallback.
// Never substitute a forecast, aggregate periods, or combine currencies.
#import "theme.typ": *

#let statements = data.at("financials", default: (:)).at("models", default: ())
#let primary-id = data.at("entities", default: ()).at(0, default: (:)).at("id", default: none)
#let primary-statements = statements.filter(m => m.entity == primary-id)
#let actuals = primary-statements.filter(m => m.id.starts-with("financials/actuals/")).sorted(
  key: m => m.period.at("end", default: m.period.start) + m.period.start,
)
#let latest = if actuals.len() > 0 { actuals.last() } else {
  primary-statements.find(m => m.id == "financials/model")
}
#let statement-type(m) = {
  if m.id.starts-with("financials/actuals/") { "Actual" }
  else if m.id.starts-with("financials/forecasts/") { "Forecast" }
  else { "Model" }
}
#let interval(p) = p.start + if "end" in p { " to " + p.end } else { "" }
#let cash(m) = m.at("balance_sheet", default: (:)).at("assets", default: (:)).at("cash_and_equivalents", default: none)

// Flows share a zero axis and a scale. Closing cash is a stock and stays separate.
#let statement-chart(m) = {
  let income = m.at("income_statement", default: (:))
  let flow = m.at("cash_flow", default: (:))
  let rows = (
    ("Revenue", income.at("revenue", default: none)),
    ("Gross profit", income.at("gross_profit", default: none)),
    ("Net income", income.at("net_income", default: none)),
    ("Operating cash flow", flow.at("operating", default: none)),
    ("Net cash change", flow.at("net_change", default: none)),
  ).filter(row => row.last() != none)
  let peak = rows.fold(0, (a, row) => calc.max(a, calc.abs(row.last())))
  let amount(v) = fmt-currency(v, currency: m.currency)
  block(width: 100%, breakable: false, inset: 16pt, radius: 5pt, fill: rgb("#F0F5F9"), {
    set text(font: font-body, size: 9pt, fill: rgb("#142E47"))
    grid(columns: (1fr, auto),
      text(weight: 700, size: 11pt, statement-type(m) + "  /  " + m.currency),
      text(font: font-mono, interval(m.period)),
    )
    v(7pt)
    if rows.len() > 0 {
      grid(columns: (108pt, 1fr, 112pt), row-gutter: 5pt, align: (left + horizon, center, right + horizon),
        ..for (title, val) in rows {
          let width = if peak == 0 { 0% } else { 100% * (calc.abs(val) / peak) }
          let bar = rect(fill: if val < 0 { rgb("#B84327") } else { rgb("#086F8A") }, width: width, height: 8pt)
          (
            text(title),
            grid(columns: (1fr, 0.8pt, 1fr), align: (right + horizon, center, left + horizon),
              if val < 0 { bar },
              rect(width: 0.8pt, height: 14pt, fill: rgb("#738A99")),
              if val > 0 { bar },
            ),
            text(font: font-mono, weight: 600, amount(val)),
          )
        }
      )
    }
    if cash(m) != none {
      v(5pt)
      line(length: 100%, stroke: 0.5pt + rgb("#BBCCDA"))
      grid(columns: (1fr, auto),
        text(weight: 600, "Closing cash and equivalents"),
        text(font: font-mono, weight: 700, amount(cash(m))),
      )
    }
    v(7pt)
    text(font: font-mono, size: 8pt, fill: rgb("#435E70"), m.id + "  /  " + m.entity)
  })
}

#let posting-summary() = {
  let records = data.at("postings", default: (:))
  text(size: 10pt, fill: rgb(color-graphite), "No actuals or model for the primary entity in this window.")
  if records.len() > 0 {
    v(6pt)
    table(
      columns: (1fr, auto, auto, auto, auto),
      inset: 7pt, stroke: 0.5pt + rgb(color-mist),
      table.header(..("Currency", "First value date", "Last value date", "Records", "Matched").map(
        h => text(weight: 600, size: 8pt, upper(h))
      )),
      ..for (currency, row) in records {
        (currency, row.first, row.last, str(row.count), str(row.matched))
      }
    )
    text(size: 9pt, fill: rgb(color-graphite),
      "These bank postings may be incomplete. Matches reflect the recorded reconciliation status and linked documents.")
  }
}

// Fundraising — equity data + financing info (SAFE terms)
#import "../theme.typ": *

#let render-fundraising() = {
  let equity = data.at("equity", default: (:))
  let fin = data.at("financials", default: (:))
  let models = fin.at("models", default: ())

  section-heading("Fundraising")

  // SAFE / financing terms from latest financial model
  if models.len() > 0 {
    let latest = models.last()
    let currency = latest.at("currency", default: entity-currency)
    let custom = latest.at("custom", default: (:))
    let financing = custom.at("financing", default: none)

    if financing != none {
      subsection-heading("Financing")

      if financing.at("founder_equity_contribution", default: none) != none {
        text(size: 9pt, weight: 500, "Founder Equity: ")
        text(size: 9pt, fmt-currency(financing.at("founder_equity_contribution", default: 0), currency: currency))
        v(4pt)
      }

      let safe = financing.at("pre_seed_safe", default: none)
      if safe != none {
        block(
          width: 100%,
          inset: 10pt,
          radius: 4pt,
          fill: rgb(color-ghost),
          stroke: (left: 3pt + rgb(color-cyan)),
          {
            text(size: 9pt, weight: 600, fill: rgb(color-ink), "Pre-Seed SAFE")
            v(4pt)
            grid(
              columns: (1fr, 1fr, 1fr),
              column-gutter: 12pt,
              {
                text(size: 8pt, fill: rgb(color-graphite), "AMOUNT")
                linebreak()
                text(size: 14pt, weight: 700, fmt-currency(safe.at("amount", default: 0), currency: currency))
              },
              {
                text(size: 8pt, fill: rgb(color-graphite), "VALUATION CAP")
                linebreak()
                text(size: 14pt, weight: 700, fmt-currency(safe.at("valuation_cap", default: 0), currency: currency))
              },
              {
                text(size: 8pt, fill: rgb(color-graphite), "DISCOUNT")
                linebreak()
                text(size: 14pt, weight: 700, str(int(float(safe.at("discount", default: 0)) * 100)) + "%")
              },
            )
            v(4pt)
            let parts = ()
            parts.push("Instrument: " + str(safe.at("instrument", default: "")))
            if safe.at("estimated_dilution", default: none) != none {
              parts.push("Est. dilution: " + str(calc.round(float(safe.at("estimated_dilution", default: 0)) * 100, digits: 1)) + "%")
            }
            if safe.at("expected_close", default: none) != none {
              parts.push("Expected close: " + str(safe.at("expected_close", default: "")))
            }
            text(size: 8pt, fill: rgb(color-graphite), parts.join(" | "))
          }
        )
        v(12pt)
      }
    }
  }

  // Equity structure (stock classes + stakeholders)
  let stock-classes = equity.at("stock_classes", default: ())
  let stakeholders = equity.at("stakeholders", default: ())

  if stock-classes.len() > 0 {
    subsection-heading("Equity Structure")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "CLASS"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "AUTHORIZED"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sc in stock-classes {
        (
          text(size: 9pt, sc.at("name", default: "")),
          text(size: 9pt, sc.at("type", default: "")),
          text(size: 9pt, fmt-number(sc.at("authorized_shares", default: 0))),
          status-badge(sc.at("status", default: "")),
        )
      }
    )
    v(8pt)
  }

  if stakeholders.len() > 0 {
    subsection-heading("Stakeholder Summary")
    table(
      columns: (1fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "PERSON"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "SHARES"),
      ),
      ..for sh in stakeholders {
        let holdings = sh.at("stock_holdings", default: ())
        let total = holdings.fold(0, (acc, h) => acc + int(h.at("quantity", default: 0)))
        (
          pathref(sh.at("person", default: "")),
          text(size: 9pt, sh.at("type", default: "")),
          text(size: 9pt, fmt-number(total)),
        )
      }
    )
  }
}

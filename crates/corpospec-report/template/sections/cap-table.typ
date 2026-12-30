// Cap Table — equity data (stock classes + stakeholders)
#import "../theme.typ": *

#let render-cap-table() = {
  let equity = data.at("equity", default: (:))
  let stock-classes = equity.at("stock_classes", default: ())
  let stakeholders = equity.at("stakeholders", default: ())

  if stock-classes.len() == 0 and stakeholders.len() == 0 { return }
  section-heading("Cap Table")

  if stock-classes.len() > 0 {
    subsection-heading("Stock Classes")
    table(
      columns: (1fr, auto, auto, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "NAME"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "AUTHORIZED"),
        text(weight: 600, size: 8pt, "PAR VALUE"),
        text(weight: 600, size: 8pt, "VOTES/SHARE"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sc in stock-classes {
        let pv = sc.at("par_value", default: none)
        let pv-str = if pv != none {
          let amt = float(pv.at("amount", default: 0))
          let cur = pv.at("currency", default: entity-currency)
          let prefix = if cur == "USD" { "$" } else if cur == "EUR" { "\u{20AC}" } else { cur + " " }
          if amt < 0.01 and amt > 0 { prefix + str(amt) } else { fmt-currency(amt, currency: cur) }
        } else { "--" }
        (
          text(size: 9pt, sc.at("name", default: "")),
          text(size: 9pt, sc.at("type", default: "")),
          text(size: 9pt, fmt-number(sc.at("authorized_shares", default: 0))),
          text(size: 9pt, pv-str),
          text(size: 9pt, str(sc.at("votes_per_share", default: "--"))),
          status-badge(sc.at("status", default: "")),
        )
      }
    )
    v(12pt)
  }

  if stakeholders.len() > 0 {
    subsection-heading("Stakeholders")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "PERSON"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "HOLDINGS"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sh in stakeholders {
        let holdings = sh.at("stock_holdings", default: ())
        let total = holdings.fold(0, (acc, h) => acc + int(h.at("quantity", default: 0)))
        let classes = holdings.map(h => h.at("stock_class", default: "")).filter(c => c != "")
        (
          pathref(sh.at("person", default: "")),
          text(size: 9pt, sh.at("type", default: "")),
          {
            text(size: 9pt, fmt-number(total) + " shares")
            if classes.len() > 0 {
              linebreak()
              for (j, cls) in classes.enumerate() {
                if j > 0 { text(size: 7pt, ", ") }
                pathref(str(cls))
              }
            }
          },
          status-badge(sh.at("relationship_status", default: "")),
        )
      }
    )
  }

  if stock-classes.len() == 0 and stakeholders.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No equity data available.")
  }
}

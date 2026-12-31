// Fundraising — recorded equity structure
#import "../theme.typ": *
#import "cap-table.typ": holder-label, direct-shareholders, share-class-label, share-authorization

#let render-fundraising() = {
  let equity = data.at("equity", default: (:))
  if equity.values().all(value => value == ()) { return }

  section-heading("Fundraising")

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
          share-class-label(sc),
          text(size: 9pt, sc.at("type", default: "")),
          share-authorization(sc),
          status-badge(sc.at("status", default: "")),
        )
      }
    )
    v(8pt)
  }

  direct-shareholders(equity)

  if stakeholders.len() > 0 {
    subsection-heading("Stakeholder Summary")
    table(
      columns: (1fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "HOLDER"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "SHARES"),
      ),
      ..for sh in stakeholders {
        let holdings = sh.at("stock_holdings", default: ())
        let total = holdings.fold(0, (acc, h) => acc + int(h.at("quantity", default: 0)))
        (
          holder-label(sh),
          text(size: 9pt, sh.at("type", default: "")),
          text(size: 9pt, fmt-number(total)),
        )
      }
    )
  }
}

// Positions and register evidence may refer to the same shares.
#import "../theme.typ": *

#let holder-label(sh) = {
  if "organization_name" in sh {
    text(size: 9pt, sh.at("organization_name"))
  } else {
    pathref(sh.at("person", default: sh.at("organization", default: sh.id)))
  }
}

#let share-class-label(sc) = {
  text(size: 9pt, sc.at("name", default: ""))
  if "entity" in sc {
    linebreak()
    pathref(sc.entity)
  }
}

#let share-authorization(sc) = {
  text(size: 9pt, fmt-number(sc.at("authorized_shares", default: 0)))
  if "reserved_shares" in sc {
    linebreak()
    text(size: 7pt, fmt-number(sc.at("reserved_shares")) + " reserved")
  }
}

#let registered-positions(registers) = {
  let latest = (:)
  for register in registers {
    let issuer = register.entity
    if register.as_of > latest.at(issuer, default: "") {
      latest.insert(issuer, register.as_of)
    }
  }
  for register in registers {
    if latest.at(register.entity) != register.as_of { continue }
    v(12pt)
    block(width: 100%, sticky: true, breakable: false, {
      subsection-heading("Share register · " + register.as_of)
      pathref(register.entity)
      v(3pt)
      text(size: 9pt, [Latest register for this issuer. Entries can also appear in the holdings above.])
    })
    table(
      columns: (1fr, 1fr, auto),
      inset: 7pt,
      stroke: 0.5pt + rgb(color-mist),
      table.header(..("HOLDER", "CLASS", "UNITS").map(label => text(weight: 600, size: 8pt, label))),
      ..for entry in register.entries {
        (
          pathref(entry.holder),
          pathref(entry.stock_class),
          text(size: 9pt, fmt-number(entry.quantity)),
        )
      }
    )
  }
}

#let direct-shareholders(equity) = {
  let shareholders = equity.at("shareholders", default: ())
  if shareholders.len() > 0 {
    v(12pt)
    subsection-heading("Direct Shareholders")
    table(
      columns: (1fr, 1fr, 1fr, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      table.header(..("ISSUER", "HOLDER", "CLASS", "UNITS").map(label => text(weight: 600, size: 8pt, label))),
      ..for sh in shareholders {
        for holding in sh.at("holdings", default: ()) {
          (
            pathref(sh.entity),
            {
              pathref(sh.party)
              if sh.at("kind", default: "") == "treasury" {
                linebreak()
                text(size: 8pt, "Treasury")
              }
            },
            pathref(holding.share_class),
            text(size: 9pt, str(holding.units)),
          )
        }
      }
    )
  }
}

#let render-cap-table() = {
  let equity = data.at("equity", default: (:))
  let stock-classes = equity.at("stock_classes", default: ())
  let stakeholders = equity.at("stakeholders", default: ())

  let registers = equity.at("share_registers", default: ())
  if stock-classes.len() == 0 and stakeholders.len() == 0 and registers.len() == 0 and equity.at("shareholders", default: ()).len() == 0 { return }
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
          share-class-label(sc),
          text(size: 9pt, sc.at("type", default: "")),
          share-authorization(sc),
          text(size: 9pt, pv-str),
          text(size: 9pt, str(sc.at("votes_per_share", default: "--"))),
          status-badge(sc.at("status", default: "")),
        )
      }
    )
    v(12pt)
  }

  direct-shareholders(equity)

  if stakeholders.len() > 0 {
    subsection-heading("Stakeholders")
    let issuers = (:)
    for sc in stock-classes {
      issuers.insert(sc.id, sc.at("entity", default: none))
    }
    table(
      columns: (1fr, auto, 1.5fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "HOLDER"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "ISSUER / CLASS"),
        text(weight: 600, size: 8pt, "UNITS"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sh in stakeholders {
        let holdings = sh.at("stock_holdings", default: ())
        for holding in (if holdings.len() > 0 { holdings } else { (none,) }) {
          (
            holder-label(sh),
            text(size: 9pt, sh.at("type", default: "")),
            if holding != none {
              let issuer = issuers.at(holding.stock_class, default: none)
              if issuer != none {
                pathref(issuer)
                linebreak()
              }
              pathref(holding.stock_class)
            } else { [—] },
            if holding != none { text(size: 9pt, fmt-number(holding.quantity)) } else { [—] },
            status-badge(sh.at("relationship_status", default: "")),
          )
        }
      }
    )
  }

  registered-positions(registers)
}

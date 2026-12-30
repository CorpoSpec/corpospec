// Jurisdiction section — German UG/GmbH profile
#import "../theme.typ": *

#let render-jurisdiction() = {
  let jur = data.at("jurisdiction", default: (:))
  let de = jur.at("de", default: none)
  if de == none { return }

  section-heading("Jurisdiction — Germany")
  anchor(de.at("id", default: "jurisdiction-de"))

  // Entity link
  text(size: 9pt, fill: rgb(color-graphite), "Entity: ")
  pathref(str(de.at("entity", default: "")))
  v(8pt)

  // Handelsregister
  let hr = de.at("handelsregister", default: none)
  if hr != none {
    subsection-heading("Handelsregister")
    table(
      columns: (120pt, 1fr),
      stroke: none,
      inset: (x: 8pt, y: 4pt),
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Court"),
      text(size: 9pt, hr.at("court", default: "")),
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Number"),
      text(size: 9pt, font: font-mono, hr.at("number", default: "")),
      ..if hr.at("euid", default: none) != none {
        (
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "EUID"),
          text(size: 9pt, font: font-mono, str(hr.at("euid", default: ""))),
        )
      } else { () },
      ..if hr.at("first_registration", default: none) != none {
        (
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "First Registration"),
          text(size: 9pt, str(hr.at("first_registration", default: ""))),
        )
      } else { () },
    )
    v(8pt)
  }

  // Stammkapital
  let sk = de.at("stammkapital", default: none)
  if sk != none {
    subsection-heading("Stammkapital")
    text(size: 12pt, weight: 700, fmt-currency(sk.at("amount", default: 0), currency: sk.at("currency", default: entity-currency)))
    if sk.at("fully_paid", default: none) != none {
      h(12pt)
      text(size: 9pt, fill: rgb(color-graphite), if sk.at("fully_paid", default: false) { "Fully paid" } else { "Not fully paid" })
    }
    v(4pt)

    let shares = sk.at("shares", default: ())
    if shares.len() > 0 {
      table(
        columns: (1fr, auto, auto),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "HOLDER"),
          text(weight: 600, size: 8pt, "NOMINAL VALUE"),
          text(weight: 600, size: 8pt, "PERCENTAGE"),
        ),
        ..for s in shares {
          (
            pathref(str(s.at("holder", default: ""))),
            text(size: 9pt, fmt-currency(s.at("nominal_value", default: 0), currency: sk.at("currency", default: entity-currency))),
            text(size: 9pt, str(calc.round(float(s.at("percentage", default: 0)) * 100, digits: 1)) + "%"),
          )
        }
      )
    }
    v(8pt)
  }

  // Geschaeftsfuehrer
  let gf = de.at("geschaeftsfuehrer", default: ())
  if gf.len() > 0 {
    subsection-heading("Geschäftsführer")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "PERSON"),
        text(weight: 600, size: 8pt, "REPRESENTATION"),
        text(weight: 600, size: 8pt, "APPOINTED"),
        text(weight: 600, size: 8pt, "§181 BGB EXEMPT"),
      ),
      ..for g in gf {
        (
          pathref(str(g.at("person", default: ""))),
          text(size: 9pt, g.at("representation", default: "")),
          text(size: 9pt, str(g.at("appointed", default: "--"))),
          text(size: 9pt, if g.at("bgb_181_exempt", default: none) != none { to-str(g.at("bgb_181_exempt", default: false)) } else { "--" }),
        )
      }
    )
    v(8pt)
  }

  // Betriebsnummer
  let bn = de.at("betriebsnummer", default: none)
  if bn != none {
    subsection-heading("Betriebsnummer")
    text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Number: ")
    text(size: 9pt, font: font-mono, bn.at("number", default: ""))
    if bn.at("kundennummer", default: none) != none {
      h(16pt)
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Kundennummer: ")
      text(size: 9pt, font: font-mono, str(bn.at("kundennummer", default: "")))
    }
    v(8pt)
  }

  // Berufsgenossenschaft
  let bg = de.at("berufsgenossenschaft", default: none)
  if bg != none {
    subsection-heading("Berufsgenossenschaft")
    text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Carrier: ")
    text(size: 9pt, bg.at("carrier", default: ""))
    if bg.at("unternehmensnummer", default: none) != none {
      h(16pt)
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Unternehmensnummer: ")
      text(size: 9pt, font: font-mono, str(bg.at("unternehmensnummer", default: "")))
    }
    if bg.at("kundennummer", default: none) != none {
      h(16pt)
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Kundennummer: ")
      text(size: 9pt, font: font-mono, str(bg.at("kundennummer", default: "")))
    }
    v(8pt)
  }

  // Wirtschaftsunterklasse
  let wz = de.at("wirtschaftsunterklasse", default: none)
  if wz != none {
    subsection-heading("Wirtschaftsunterklasse")
    text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Code: ")
    text(size: 9pt, font: font-mono, wz.at("code", default: ""))
    if wz.at("description", default: none) != none {
      h(16pt)
      text(size: 9pt, str(wz.at("description", default: "")))
    }
    v(8pt)
  }

  // Retention periods
  let ret = de.at("retention_periods", default: ())
  if ret.len() > 0 {
    subsection-heading("Document Retention Periods")
    table(
      columns: (1fr, auto, 1fr),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "DOCUMENT TYPE"),
        text(weight: 600, size: 8pt, "YEARS"),
        text(weight: 600, size: 8pt, "LEGAL BASIS"),
      ),
      ..for r in ret {
        (
          text(size: 9pt, r.at("document_type", default: "")),
          text(size: 9pt, str(r.at("years", default: 0))),
          text(size: 8pt, fill: rgb(color-graphite), str(r.at("legal_basis", default: ""))),
        )
      }
    )
  }
}

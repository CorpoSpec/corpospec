// Entity & Legal Structure section
#import "../theme.typ": *
#import "cap-table.typ": holder-label, direct-shareholders, share-class-label, share-authorization

#let render-entity() = {
  let entities = data.at("entities", default: ())
  if entities.len() == 0 { return }

  section-heading("Entity & Legal Structure")

  for entity in entities {
    anchor(entity.at("id", default: "entity"))

    // Per-entity heading to disambiguate multi-entity reports
    subsection-heading(entity.at("legal_name", default: "Entity"))

    // Entity overview table
    let rows = ()
    rows.push(("Legal Name", entity.at("legal_name", default: "")))
    if entity.at("trade_name", default: none) != none {
      rows.push(("Trade Name", entity.at("trade_name", default: "")))
    }
    rows.push(("Type", entity.at("type", default: "")))
    let business = entity.at("business_type", default: none)
    if business != none and data.at("report_config", default: (:)).at("profile", default: "") == "data-room" {
      rows.push(("Business type", business.replace("_", " ").replace("b2b", "B2B").replace("b2c", "B2C")))
    }
    if entity.at("legal_form", default: none) != none {
      rows.push(("Legal Form", entity.at("legal_form", default: "")))
    }
    rows.push(("Jurisdiction", entity.at("jurisdiction", default: "")))
    rows.push(("Status", entity.at("status", default: "")))
    if entity.at("company_purpose", default: none) != none {
      rows.push(("Purpose", entity.at("company_purpose", default: "")))
    }
    if entity.at("date_of_incorporation", default: none) != none {
      rows.push(("Incorporated", entity.at("date_of_incorporation", default: "")))
    } else {
      rows.push(("Incorporated", "TBD"))
    }
    if entity.at("registration_number", default: none) != none {
      rows.push(("Registration #", entity.at("registration_number", default: "")))
    }
    if entity.at("registration_authority", default: none) != none {
      rows.push(("Authority", entity.at("registration_authority", default: "")))
    }
    if entity.at("registered_seat", default: none) != none {
      rows.push(("Registered Seat", entity.at("registered_seat", default: "")))
    }
    if entity.at("lei", default: none) != none {
      rows.push(("LEI", entity.at("lei", default: "")))
    }
    if entity.at("url", default: none) != none {
      rows.push(("URL", entity.at("url", default: "")))
    }

    let emp = entity.at("number_of_employees", default: none)
    if emp != none {
      rows.push(("Employees", str(emp.at("value", default: 0)) + " (as of " + emp.at("as_of", default: "") + ")"))
    }

    table(
      columns: (120pt, 1fr),
      stroke: none,
      inset: (x: 8pt, y: 6pt),
      ..for (lbl, value) in rows {
        (
          text(font: font-body, size: 9pt, weight: 600, fill: rgb(color-graphite), upper(lbl)),
          text(font: font-body, size: 10pt, fill: rgb(color-ink), str(value)),
        )
      }
    )

    // Address — show all fields, TBD for missing
    let addr = entity.at("address", default: none)
    if addr != none {
      v(8pt)
      subsection-heading("Address")
      let street = addr.at("street", default: none)
      let city = addr.at("city", default: none)
      let state = addr.at("state", default: none)
      let postal = addr.at("postal_code", default: none)
      let country = addr.at("country", default: "")

      table(
        columns: (100pt, 1fr),
        stroke: none,
        inset: (x: 8pt, y: 3pt),
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Street"),
        text(size: 10pt, if street != none { str(street) } else { text(fill: rgb(color-silver), "TBD") }),
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "City"),
        text(size: 10pt, if city != none { str(city) } else { text(fill: rgb(color-silver), "TBD") }),
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "State"),
        text(size: 10pt, if state != none { str(state) } else { text(fill: rgb(color-silver), "TBD") }),
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Postal Code"),
        text(size: 10pt, if postal != none { str(postal) } else { text(fill: rgb(color-silver), "TBD") }),
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Country"),
        text(size: 10pt, country),
      )
    }

    // Contact
    let contact = entity.at("contact", default: none)
    if contact != none {
      v(4pt)
      if contact.at("email", default: none) != none {
        text(size: 9pt, fill: rgb(color-graphite), "Email: ")
        text(size: 10pt, contact.at("email", default: ""))
      }
      if contact.at("phone", default: none) != none {
        h(16pt)
        text(size: 9pt, fill: rgb(color-graphite), "Phone: ")
        text(size: 10pt, contact.at("phone", default: ""))
      }
    }

    // Tax IDs
    let tax-ids = entity.at("tax_ids", default: ())
    if tax-ids.len() > 0 {
      v(8pt)
      subsection-heading("Tax Identifiers")
      table(
        columns: (auto, 1fr, auto, 1fr),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "TYPE"),
          text(weight: 600, size: 8pt, "VALUE"),
          text(weight: 600, size: 8pt, "COUNTRY"),
          text(weight: 600, size: 8pt, "DESCRIPTION"),
        ),
        ..for tid in tax-ids {
          (
            text(size: 9pt, tid.at("id_type", default: "")),
            text(size: 9pt, font: font-mono, tid.at("value", default: "")),
            text(size: 9pt, str(tid.at("country", default: "--"))),
            text(size: 8pt, fill: rgb(color-graphite), str(tid.at("description", default: ""))),
          )
        }
      )
    }

    // Founders — linked to People section
    let founders = entity.at("founders", default: ())
    if founders.len() > 0 {
      v(8pt)
      subsection-heading("Founders")
      for f in founders {
        pathref(str(f))
        linebreak()
      }
    }

    // Subsidiaries — linked
    let subs = entity.at("subsidiaries", default: ())
    if subs.len() > 0 {
      v(8pt)
      subsection-heading("Subsidiaries")
      for s in subs {
        pathref(str(s))
        linebreak()
      }
    }

    // Parent organization — linked
    if entity.at("parent_organization", default: none) != none {
      v(4pt)
      text(size: 9pt, fill: rgb(color-graphite), "Parent: ")
      pathref(entity.at("parent_organization", default: ""))
    }
  }

  // --- Equity Structure ---
  let equity = data.at("equity", default: (:))
  let stock-classes = equity.at("stock_classes", default: ())
  let stakeholders = equity.at("stakeholders", default: ())

  if stock-classes.len() > 0 {
    v(16pt)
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
  }

  // Stock class detail cards
  for sc in stock-classes {
    anchor(sc.at("id", default: ""))
    let has-details = (
      sc.at("board_approval_date", default: none) != none or
      sc.at("notes", default: none) != none or
      sc.at("conversion_ratio", default: none) != none or
      sc.at("liquidation_preference", default: none) != none or
      sc.at("anti_dilution", default: none) != none
    )
    if has-details {
      block(
        width: 100%,
        inset: 8pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 6pt,
        {
          text(size: 9pt, weight: 600, sc.at("name", default: ""))
          if sc.at("board_approval_date", default: none) != none {
            h(12pt)
            text(size: 8pt, fill: rgb(color-graphite), "Board approval: " + str(sc.at("board_approval_date", default: "")))
          }
          let detail-parts = ()
          if sc.at("conversion_ratio", default: none) != none {
            detail-parts.push("Conversion: " + str(sc.at("conversion_ratio", default: "")) + "x")
          }
          if sc.at("liquidation_preference", default: none) != none {
            detail-parts.push("Liquidation pref: " + str(sc.at("liquidation_preference", default: "")) + "x")
          }
          if sc.at("anti_dilution", default: none) != none {
            detail-parts.push("Anti-dilution: " + str(sc.at("anti_dilution", default: "")))
          }
          if detail-parts.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), detail-parts.join(" | "))
          }
          if sc.at("notes", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-steel), str(sc.at("notes", default: "")))
          }
        }
      )
    }
  }

  direct-shareholders(equity)

  if stakeholders.len() > 0 {
    v(12pt)
    subsection-heading("Stakeholders")

    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "HOLDER"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "HOLDINGS"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sh in stakeholders {
        let holdings = sh.at("stock_holdings", default: ())
        let total = holdings.fold(0, (acc, h) => acc + int(h.at("quantity", default: 0)))
        let classes = holdings.map(h => h.at("stock_class", default: "")).filter(c => c != "")
        (
          holder-label(sh),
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

    // Stakeholder detail cards — options, convertibles, vesting
    for sh in stakeholders {
      let options = sh.at("options", default: ())
      let convertibles = sh.at("convertibles", default: ())
      let holdings = sh.at("stock_holdings", default: ())
      let has-details = options.len() > 0 or convertibles.len() > 0 or holdings.any(h => h.at("acquisition_date", default: none) != none or h.at("vesting", default: none) != none)
      if has-details {
        block(
          width: 100%,
          inset: 10pt,
          radius: 4pt,
          stroke: 0.5pt + rgb(color-mist),
          below: 8pt,
          breakable: true,
          {
            text(size: 9pt, weight: 600, "Stakeholder: ")
            holder-label(sh)
            v(4pt)

            // Stock holdings with acquisition and vesting details
            for h in holdings {
              if h.at("acquisition_date", default: none) != none or h.at("vesting", default: none) != none {
                text(size: 8pt, weight: 500, "Holding: ")
                pathref(str(h.at("stock_class", default: "")))
                text(size: 8pt, " (" + str(h.at("quantity", default: 0)) + " shares)")
                if h.at("acquisition_date", default: none) != none {
                  text(size: 8pt, fill: rgb(color-graphite), " acquired " + str(h.at("acquisition_date", default: "")))
                }
                let vest = h.at("vesting", default: none)
                if vest != none {
                  linebreak()
                  text(size: 8pt, fill: rgb(color-graphite),
                    "Vesting: " + vest.at("schedule", default: "") + " from " + vest.at("start_date", default: ""))
                  if vest.at("cliff_months", default: none) != none {
                    text(size: 8pt, fill: rgb(color-graphite), " (cliff: " + str(vest.at("cliff_months", default: "")) + " months)")
                  }
                  if vest.at("acceleration", default: none) != none {
                    text(size: 8pt, fill: rgb(color-graphite), " | acceleration: " + str(vest.at("acceleration", default: "")))
                  }
                }
                v(4pt)
              }
            }

            // Stock options
            if options.len() > 0 {
              text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Stock Options")
              v(2pt)
              table(
                columns: (1fr, auto, auto, auto, auto),
                inset: 6pt,
                stroke: 0.5pt + rgb(color-mist),
                fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
                table.header(
                  text(weight: 600, size: 7pt, "STOCK CLASS"),
                  text(weight: 600, size: 7pt, "QUANTITY"),
                  text(weight: 600, size: 7pt, "EXERCISE PRICE"),
                  text(weight: 600, size: 7pt, "GRANT / EXPIRY"),
                  text(weight: 600, size: 7pt, "VESTING"),
                ),
                ..for opt in options {
                  let ep = opt.at("exercise_price", default: none)
                  let ep-str = if ep != none { fmt-currency(ep.at("amount", default: 0), currency: ep.at("currency", default: entity-currency)) } else { "--" }
                  let dates = ()
                  if opt.at("grant_date", default: none) != none { dates.push(str(opt.at("grant_date", default: ""))) }
                  if opt.at("expiration_date", default: none) != none { dates.push(str(opt.at("expiration_date", default: ""))) }
                  let vest = opt.at("vesting", default: none)
                  let vest-str = if vest != none {
                    vest.at("schedule", default: "") + " from " + vest.at("start_date", default: "")
                  } else { "--" }
                  (
                    { pathref(str(opt.at("stock_class", default: ""))) },
                    text(size: 8pt, fmt-number(opt.at("quantity", default: 0))),
                    text(size: 8pt, ep-str),
                    text(size: 8pt, dates.join(" / ")),
                    text(size: 7pt, fill: rgb(color-graphite), vest-str),
                  )
                }
              )
            }

            // Convertible instruments
            if convertibles.len() > 0 {
              v(4pt)
              text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Convertible Instruments")
              v(2pt)
              table(
                columns: (auto, auto, auto, auto, auto),
                inset: 6pt,
                stroke: 0.5pt + rgb(color-mist),
                fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
                table.header(
                  text(weight: 600, size: 7pt, "TYPE"),
                  text(weight: 600, size: 7pt, "AMOUNT"),
                  text(weight: 600, size: 7pt, "VAL CAP"),
                  text(weight: 600, size: 7pt, "DISCOUNT"),
                  text(weight: 600, size: 7pt, "DATE / TRIGGER"),
                ),
                ..for ci in convertibles {
                  let inv = ci.at("investment_amount", default: (:))
                  let trigger-parts = ()
                  if ci.at("date", default: none) != none { trigger-parts.push(str(ci.at("date", default: ""))) }
                  if ci.at("conversion_trigger", default: none) != none { trigger-parts.push(str(ci.at("conversion_trigger", default: ""))) }
                  (
                    text(size: 8pt, ci.at("instrument_type", default: "")),
                    text(size: 8pt, fmt-currency(inv.at("amount", default: 0), currency: inv.at("currency", default: entity-currency))),
                    text(size: 8pt, if ci.at("valuation_cap", default: none) != none { fmt-currency(ci.at("valuation_cap", default: 0)) } else { "--" }),
                    text(size: 8pt, if ci.at("discount_rate", default: none) != none { str(int(float(ci.at("discount_rate", default: 0)) * 100)) + "%" } else { "--" }),
                    text(size: 7pt, fill: rgb(color-graphite), trigger-parts.join(" | ")),
                  )
                }
              )
            }
          }
        )
      }
    }
  }
}

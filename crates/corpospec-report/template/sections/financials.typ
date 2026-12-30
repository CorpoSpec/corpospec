// Financials section — CFO-level summary with income statement, balance sheet, cash flow, forecasts
#import "../theme.typ": *

#let render-financials() = {
  let fin = data.at("financials", default: (:))
  let models = fin.at("models", default: ())

  section-heading("Financials")

  if models.len() == 0 {
    text(size: 10pt, fill: rgb(color-graphite), "No financial data available.")
    return
  }

  // --- Executive Summary KPIs ---
  // Extract key figures from the latest model (last in the list, or the forecast)
  let latest = models.last()
  let latest-currency = latest.at("currency", default: entity-currency)
  let latest-bs = latest.at("balance_sheet", default: (:))
  let latest-is = latest.at("income_statement", default: (:))
  let latest-cf = latest.at("cash_flow", default: (:))
  let latest-custom = latest.at("custom", default: (:))
  let latest-cash = float(latest-bs.at("assets", default: (:)).at("cash_and_equivalents", default: 0))
  let latest-net = float(latest-is.at("net_income", default: 0))
  let latest-opex = latest-is.at("operating_expenses", default: (:))
  let latest-opex-total = {
    let rd = float(latest-opex.at("research_and_development", default: 0))
    let sm = float(latest-opex.at("sales_and_marketing", default: 0))
    let ga = float(latest-opex.at("general_and_administrative", default: 0))
    rd + sm + ga
  }

  // Try to extract burn rate and runway from custom
  let burn-label = "--"
  let burn-value = 0
  let runway-label = "--"
  let km = latest-custom.at("key_metrics_projected", default: none)
  if km != none {
    let br = km.at("burn_rate", default: none)
    if br != none {
      burn-value = float(br.at("average", default: 0))
      burn-label = fmt-currency(int(calc.abs(burn-value)), currency: latest-currency) + "/mo"
    }
    let rw = km.at("runway", default: none)
    if rw != none {
      let rw-val = rw.at("at_quarter_end", default: "--")
      if rw-val != "--" and rw-val != none and str(rw-val) != "--" {
        runway-label = str(rw-val) + " months"
      }
    }
  }
  // Fallback: compute from recurring expenses
  if burn-value == 0 {
    let mre = latest-custom.at("monthly_recurring_expenses", default: none)
    if mre != none {
      let total = float(mre.at("total", default: 0))
      if total > 0 {
        burn-value = total
        burn-label = fmt-currency(int(total), currency: latest-currency) + "/mo"
      }
    }
  }
  // Compute runway from cash and burn rate if not explicitly set
  if runway-label == "--" and burn-value != 0 and latest-cash > 0 {
    let months = int(calc.round(latest-cash / calc.abs(burn-value)))
    if months > 0 {
      runway-label = str(months) + " months"
    }
  }

  subsection-heading("Executive Summary")

  grid(
    columns: (1fr, 1fr, 1fr, 1fr),
    column-gutter: 8pt,
    kpi-card("Cash Position", fmt-currency(int(latest-cash), currency: latest-currency)),
    kpi-card("Burn Rate", burn-label),
    kpi-card("Runway", runway-label),
    kpi-card("Net Income", fmt-currency(int(latest-net), currency: latest-currency),
      subtitle: if latest-net < 0 { "pre-revenue" } else { none }),
  )

  v(16pt)

  // --- Financial Models ---
  for model in models {
    anchor(model.at("id", default: ""))

    let period = model.at("period", default: (:))
    let currency = model.at("currency", default: entity-currency)
    let period-label = period.at("start", default: "")
    if period.at("end", default: none) != none {
      period-label = period-label + " to " + period.at("end", default: "")
    }
    let period-type = period.at("type", default: "")
    let custom = model.at("custom", default: (:))

    // Model header card
    block(
      width: 100%,
      inset: 12pt,
      radius: 4pt,
      stroke: 0.5pt + rgb(color-mist),
      below: 12pt,
      breakable: true,
      {
        // Title row
        grid(
          columns: (1fr, auto, auto),
          column-gutter: 8pt,
          text(size: 12pt, weight: 600, model.at("id", default: "Financial Period")),
          {
            if custom.at("forecast_type", default: none) != none {
              status-badge(custom.at("forecast_type", default: ""))
            } else if custom.at("stage", default: none) != none {
              status-badge(custom.at("stage", default: ""))
            }
          },
          text(size: 9pt, fill: rgb(color-graphite), period-label),
        )

        v(2pt)
        text(size: 8pt, fill: rgb(color-graphite),
          "Currency: " + currency
          + " | Period: " + period-type)
        if custom.at("confidence", default: none) != none {
          text(size: 8pt, fill: rgb(color-graphite), " | Confidence: " + str(custom.at("confidence", default: "")))
        }

        // Entity — linked
        if model.at("entity", default: none) != none {
          h(8pt)
          text(size: 8pt, fill: rgb(color-graphite), "Entity: ")
          pathref(str(model.at("entity", default: "")))
        }

        // Description (handle multiline YAML strings)
        if custom.at("description", default: none) != none {
          v(6pt)
          let desc = str(custom.at("description", default: "")).replace("\n", " ").trim()
          text(size: 9pt, fill: rgb(color-steel), desc)
        }

        v(8pt)

        // === Income Statement ===
        let income = model.at("income_statement", default: none)
        if income != none {
          block(
            width: 100%,
            inset: 10pt,
            radius: 4pt,
            fill: rgb(color-ghost),
            below: 8pt,
            {
              text(size: 10pt, weight: 600, fill: rgb(color-ink), "Income Statement")
              v(6pt)

              let rows = ()
              rows.push(("Revenue", income.at("revenue", default: 0), true, false))
              if income.at("cost_of_revenue", default: none) != none {
                rows.push(("Cost of Revenue", income.at("cost_of_revenue", default: 0), false, false))
              }
              if income.at("gross_profit", default: none) != none {
                rows.push(("Gross Profit", income.at("gross_profit", default: 0), true, true))
              }
              let opex = income.at("operating_expenses", default: none)
              if opex != none {
                if opex.at("research_and_development", default: none) != none {
                  rows.push(("  R&D", opex.at("research_and_development", default: 0), false, false))
                }
                if opex.at("sales_and_marketing", default: none) != none {
                  rows.push(("  Sales & Marketing", opex.at("sales_and_marketing", default: 0), false, false))
                }
                if opex.at("general_and_administrative", default: none) != none {
                  rows.push(("  G&A", opex.at("general_and_administrative", default: 0), false, false))
                }
              }
              if income.at("operating_income", default: none) != none {
                rows.push(("Operating Income", income.at("operating_income", default: 0), true, true))
              }
              rows.push(("Net Income", income.at("net_income", default: 0), true, true))

              table(
                columns: (1fr, auto),
                inset: (x: 8pt, y: 3pt),
                stroke: none,
                ..for (label, val, bold, separator) in rows {
                  let amount = fmt-currency(val, currency: currency)
                  let is-negative = float(val) < 0
                  if separator {
                    (
                      table.cell(colspan: 2, line(length: 100%, stroke: 0.25pt + rgb(color-mist))),
                    )
                  }
                  (
                    text(size: 9pt, weight: if bold { 600 } else { 400 }, label),
                    text(
                      size: 9pt,
                      weight: if bold { 600 } else { 400 },
                      fill: if is-negative { rgb(color-error) } else { rgb(color-ink) },
                      amount,
                    ),
                  )
                }
              )
            }
          )
        }

        // === Balance Sheet ===
        let bs = model.at("balance_sheet", default: none)
        if bs != none {
          block(
            width: 100%,
            inset: 10pt,
            radius: 4pt,
            fill: rgb(color-ghost),
            below: 8pt,
            {
              text(size: 10pt, weight: 600, fill: rgb(color-ink), "Balance Sheet")
              v(6pt)

              let assets = bs.at("assets", default: (:))
              let liabilities = bs.at("liabilities", default: (:))
              let equity = bs.at("equity", default: (:))

              grid(
                columns: (1fr, 1fr, 1fr),
                column-gutter: 16pt,
                {
                  text(size: 9pt, weight: 600, fill: rgb(color-success), "ASSETS")
                  v(4pt)
                  if assets.at("cash_and_equivalents", default: none) != none {
                    text(size: 8pt, fill: rgb(color-graphite), "Cash & Equivalents")
                    linebreak()
                    text(size: 11pt, weight: 600, fmt-currency(assets.at("cash_and_equivalents", default: 0), currency: currency))
                    v(4pt)
                  }
                  if assets.at("accounts_receivable", default: none) != none and float(assets.at("accounts_receivable", default: 0)) > 0 {
                    text(size: 8pt, fill: rgb(color-graphite), "Accounts Receivable")
                    linebreak()
                    text(size: 9pt, fmt-currency(assets.at("accounts_receivable", default: 0), currency: currency))
                    v(4pt)
                  }
                  line(length: 100%, stroke: 0.5pt + rgb(color-mist))
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-graphite), "Total Assets")
                  linebreak()
                  text(size: 11pt, weight: 700, fmt-currency(assets.at("total_assets", default: 0), currency: currency))
                },
                {
                  text(size: 9pt, weight: 600, fill: rgb(color-error), "LIABILITIES")
                  v(4pt)
                  if liabilities.at("accounts_payable", default: none) != none and float(liabilities.at("accounts_payable", default: 0)) > 0 {
                    text(size: 8pt, fill: rgb(color-graphite), "Accounts Payable")
                    linebreak()
                    text(size: 9pt, fmt-currency(liabilities.at("accounts_payable", default: 0), currency: currency))
                    v(4pt)
                  }
                  line(length: 100%, stroke: 0.5pt + rgb(color-mist))
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-graphite), "Total Liabilities")
                  linebreak()
                  text(size: 11pt, weight: 700, fmt-currency(liabilities.at("total_liabilities", default: 0), currency: currency))
                },
                {
                  text(size: 9pt, weight: 600, fill: rgb(color-cyan), "EQUITY")
                  v(4pt)
                  line(length: 100%, stroke: 0.5pt + rgb(color-mist))
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-graphite), "Total Equity")
                  linebreak()
                  text(size: 11pt, weight: 700, fmt-currency(equity.at("total_equity", default: 0), currency: currency))
                },
              )
            }
          )
        }

        // === Cash Flow ===
        let cf = model.at("cash_flow", default: none)
        if cf != none {
          block(
            width: 100%,
            inset: 10pt,
            radius: 4pt,
            fill: rgb(color-ghost),
            below: 8pt,
            {
              text(size: 10pt, weight: 600, fill: rgb(color-ink), "Cash Flow Statement")
              v(6pt)

              let items = ()
              if cf.at("operating", default: none) != none {
                items.push(("Operating Activities", cf.at("operating", default: 0)))
              }
              if cf.at("investing", default: none) != none {
                items.push(("Investing Activities", cf.at("investing", default: 0)))
              }
              if cf.at("financing", default: none) != none {
                items.push(("Financing Activities", cf.at("financing", default: 0)))
              }

              // Waterfall-style bars
              let max-val = items.fold(1, (acc, item) => calc.max(acc, calc.abs(float(item.at(1)))))

              for (label, val) in items {
                let v-float = float(val)
                let is-positive = v-float >= 0
                let bar-width = if max-val > 0 { calc.abs(v-float) / max-val * 100 } else { 0 }
                grid(
                  columns: (120pt, 1fr, auto),
                  column-gutter: 8pt,
                  align: (left, left, right),
                  text(size: 9pt, label),
                  {
                    if v-float != 0 {
                      box(
                        height: 16pt,
                        width: calc.min(bar-width, 100) * 1%,
                        radius: 2pt,
                        fill: if is-positive { rgb(color-success).lighten(30%) } else { rgb(color-error).lighten(40%) },
                      )
                    }
                  },
                  text(size: 9pt, weight: 500,
                    fill: if is-positive { rgb(color-success) } else { rgb(color-error) },
                    fmt-currency(val, currency: currency)),
                )
                v(3pt)
              }

              // Net change
              if cf.at("net_change", default: none) != none {
                line(length: 100%, stroke: 0.5pt + rgb(color-mist))
                v(4pt)
                grid(
                  columns: (120pt, 1fr, auto),
                  column-gutter: 8pt,
                  align: (left, left, right),
                  text(size: 9pt, weight: 600, "Net Change in Cash"),
                  [],
                  text(size: 10pt, weight: 700,
                    fill: if float(cf.at("net_change", default: 0)) >= 0 { rgb(color-success) } else { rgb(color-error) },
                    fmt-currency(cf.at("net_change", default: 0), currency: currency)),
                )
              }
            }
          )
        }

        // === Monthly Breakdown (Cash Burn Chart) ===
        let months = custom.at("monthly_breakdown", default: ())
        if months.len() > 0 {
          v(4pt)
          text(size: 10pt, weight: 600, fill: rgb(color-ink), "Monthly Cash Burn")
          v(6pt)

          // Table with monthly data
          table(
            columns: (auto, auto, auto, auto, auto),
            inset: 8pt,
            stroke: 0.5pt + rgb(color-mist),
            fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
            table.header(
              text(weight: 600, size: 8pt, "MONTH"),
              text(weight: 600, size: 8pt, "EXPENSES"),
              text(weight: 600, size: 8pt, "INFLOWS"),
              text(weight: 600, size: 8pt, "ENDING CASH"),
              text(weight: 600, size: 8pt, "BURN BAR"),
            ),
            ..for m in months {
              let raw-expenses = m.at("expenses", default: 0)
              let expenses = if type(raw-expenses) == dictionary { float(raw-expenses.at("total", default: 0)) } else { float(raw-expenses) }
              let inflows = {
                let ci = m.at("cash_inflow", default: none)
                if ci != none and type(ci) == dictionary {
                  ci.values().fold(0, (acc, v) => acc + float(v))
                } else { 0 }
              }
              let ending = float(m.at("ending_cash", default: 0))
              let max-expense = months.fold(1, (acc, mo) => {
                let re = mo.at("expenses", default: 0)
                let ev = if type(re) == dictionary { float(re.at("total", default: 0)) } else { float(re) }
                calc.max(acc, ev)
              })
              let bar-pct = if max-expense > 0 { expenses / max-expense } else { 0 }
              (
                text(size: 9pt, weight: 500, m.at("month", default: "")),
                text(size: 9pt, fill: rgb(color-error), fmt-currency(int(expenses), currency: currency)),
                text(size: 9pt, fill: if inflows > 0 { rgb(color-success) } else { rgb(color-graphite) },
                  if inflows > 0 { fmt-currency(int(inflows), currency: currency) } else { "--" }),
                text(size: 9pt, weight: 600, fmt-currency(int(ending), currency: currency)),
                {
                  box(width: 60pt, height: 12pt, radius: 3pt, fill: rgb(color-mist), clip: true,
                    box(width: bar-pct * 100%, height: 12pt, fill: rgb(color-error).lighten(30%))
                  )
                },
              )
            }
          )
        }

        // === OpEx Classification ===
        let opex-class = custom.at("opex_classification", default: none)
        if opex-class != none {
          v(8pt)
          text(size: 10pt, weight: 600, fill: rgb(color-ink), "Operating Expense Breakdown")
          v(6pt)

          for (category, key) in (("Research & Development", "research_and_development"), ("General & Administrative", "general_and_administrative"), ("Sales & Marketing", "sales_and_marketing")) {
            let cat = opex-class.at(key, default: none)
            if cat != none and float(cat.at("total", default: 0)) > 0 {
              block(
                width: 100%,
                inset: 8pt,
                radius: 4pt,
                stroke: 0.5pt + rgb(color-mist),
                below: 6pt,
                {
                  grid(
                    columns: (1fr, auto),
                    text(size: 9pt, weight: 600, category),
                    text(size: 9pt, weight: 700, fmt-currency(cat.at("total", default: 0), currency: currency)),
                  )
                  let items = cat.at("items", default: ())
                  if items.len() > 0 {
                    v(2pt)
                    for item in items {
                      text(size: 8pt, fill: rgb(color-steel), sym.bullet + " " + str(item))
                      linebreak()
                    }
                  }
                  if cat.at("note", default: none) != none {
                    text(size: 8pt, fill: rgb(color-graphite), style: "italic", str(cat.at("note", default: "")))
                  }
                }
              )
            }
          }
        }

        // === Financing ===
        let financing = custom.at("financing", default: none)
        if financing != none {
          v(8pt)
          text(size: 10pt, weight: 600, fill: rgb(color-ink), "Financing")
          v(6pt)

          // Founder equity
          if financing.at("founder_equity_contribution", default: none) != none {
            text(size: 9pt, weight: 500, "Founder Equity: ")
            text(size: 9pt, fmt-currency(financing.at("founder_equity_contribution", default: 0), currency: currency))
            v(4pt)
          }

          // SAFE terms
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
                if safe.at("note", default: none) != none {
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-steel), style: "italic", str(safe.at("note", default: "")))
                }
              }
            )
          }
        }

        // === Assumptions ===
        let assumptions = custom.at("assumptions", default: ())
        if assumptions.len() > 0 {
          v(8pt)
          text(size: 10pt, weight: 600, fill: rgb(color-ink), "Key Assumptions")
          v(4pt)

          for asm in assumptions {
            block(
              width: 100%,
              inset: 8pt,
              radius: 4pt,
              stroke: 0.5pt + rgb(color-mist),
              below: 4pt,
              {
                grid(
                  columns: (auto, 1fr),
                  column-gutter: 8pt,
                  text(size: 8pt, font: font-mono, weight: 600, fill: rgb(color-graphite), asm.at("id", default: "")),
                  text(size: 9pt, str(asm.at("description", default: ""))),
                )
                if asm.at("evidence", default: none) != none {
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-steel), "Evidence: " + str(asm.at("evidence", default: "")))
                }
                if asm.at("risk", default: none) != none {
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-error).lighten(20%), "Risk: " + str(asm.at("risk", default: "")))
                }
                if asm.at("invalidation_condition", default: none) != none {
                  v(2pt)
                  text(size: 8pt, fill: rgb(color-amber), "Invalidation: " + str(asm.at("invalidation_condition", default: "")))
                }
              }
            )
          }
        }

        // === Key Metrics Projected ===
        if km != none {
          v(8pt)
          text(size: 10pt, weight: 600, fill: rgb(color-ink), "Key Metrics (Projected)")
          v(6pt)

          let br = km.at("burn_rate", default: none)
          let rw = km.at("runway", default: none)

          grid(
            columns: (1fr, 1fr),
            column-gutter: 12pt,
            rows: auto,
            if br != none {
              block(
                width: 100%,
                inset: 10pt,
                radius: 4pt,
                fill: rgb(color-ghost),
                stroke: 0.5pt + rgb(color-mist),
                {
                  text(size: 8pt, weight: 600, fill: rgb(color-graphite), "MONTHLY BURN RATE")
                  linebreak()
                  text(size: 16pt, weight: 700, fill: rgb(color-error),
                    fmt-currency(int(float(br.at("average", default: 0))), currency: br.at("unit", default: entity-currency)) + "/mo")
                  if br.at("metric", default: none) != none {
                    v(2pt)
                    pathref(str(br.at("metric", default: "")))
                  }
                }
              )
            },
            if rw != none {
              // Compute runway: use explicit value or derive from cash/burn
              let rw-val = rw.at("at_quarter_end", default: "--")
              let rw-display = if rw-val != "--" and rw-val != none and str(rw-val) != "--" and str(rw-val) != "0" {
                str(rw-val) + " months"
              } else {
                // Derive from cash position and burn rate
                let model-cash = float(model.at("balance_sheet", default: (:)).at("assets", default: (:)).at("cash_and_equivalents", default: 0))
                let model-burn = if br != none { calc.abs(float(br.at("average", default: 0))) } else { 0.0 }
                if model-cash > 0 and model-burn > 0 {
                  let computed = int(calc.round(model-cash / model-burn))
                  if computed > 0 { str(computed) + " months" } else { "-- months" }
                } else {
                  "-- months"
                }
              }
              block(
                width: 100%,
                inset: 10pt,
                radius: 4pt,
                fill: rgb(color-ghost),
                stroke: 0.5pt + rgb(color-mist),
                {
                  text(size: 8pt, weight: 600, fill: rgb(color-graphite), "CASH RUNWAY")
                  linebreak()
                  text(size: 16pt, weight: 700, fill: rgb(color-success), rw-display)
                  if rw.at("note", default: none) != none {
                    v(2pt)
                    text(size: 7.5pt, fill: rgb(color-steel), str(rw.at("note", default: "")))
                  }
                  if rw.at("metric", default: none) != none {
                    v(2pt)
                    pathref(str(rw.at("metric", default: "")))
                  }
                }
              )
            },
          )
        }

        // === Notes ===
        let notes = custom.at("notes", default: ())
        if notes.len() > 0 {
          v(8pt)
          text(size: 9pt, weight: 600, "Notes")
          v(2pt)
          for n in notes {
            text(size: 8pt, fill: rgb(color-steel), sym.bullet + " " + str(n))
            linebreak()
          }
        }

        // === Related metrics — linked ===
        let rel-m = custom.at("related_metrics", default: none)
        if rel-m != none and type(rel-m) == dictionary {
          v(4pt)
          text(size: 8pt, fill: rgb(color-graphite), "Related metrics: ")
          let first = true
          for (key, val) in rel-m.pairs() {
            if type(val) == dictionary and val.at("metric", default: none) != none {
              if not first { text(size: 8pt, ", ") }
              pathref(str(val.at("metric", default: "")))
              first = false
            }
          }
        }

        // === Founder contribution — linked ===
        let contrib = custom.at("founder_contribution", default: none)
        if contrib != none {
          v(4pt)
          text(size: 8pt, fill: rgb(color-graphite), "Contributor: ")
          pathref(str(contrib.at("contributor", default: "")))
        }
      }
    )
  }

  // --- Bank Accounts ---
  let bank = fin.at("bank_accounts", default: none)
  if bank != none {
    subsection-heading("Bank Accounts")
    let accounts = bank.at("accounts", default: ())
    if accounts.len() > 0 {
      table(
        columns: (1fr, auto, auto, auto, auto),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "NAME"),
          text(weight: 600, size: 8pt, "BANK"),
          text(weight: 600, size: 8pt, "TYPE"),
          text(weight: 600, size: 8pt, "CURRENCY"),
          text(weight: 600, size: 8pt, "STATUS"),
        ),
        ..for acc in accounts {
          (
            {
              text(size: 9pt, acc.at("name", default: ""))
              if acc.at("iban_last4", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " (***" + str(acc.at("iban_last4", default: "")) + ")")
              }
            },
            text(size: 9pt, acc.at("bank", default: "")),
            text(size: 9pt, acc.at("type", default: "")),
            {
              text(size: 9pt, acc.at("currency", default: ""))
              let date-parts = ()
              if acc.at("opened", default: none) != none { date-parts.push("opened " + str(acc.at("opened", default: ""))) }
              if acc.at("closed", default: none) != none { date-parts.push("closed " + str(acc.at("closed", default: ""))) }
              if date-parts.len() > 0 {
                linebreak()
                text(size: 7pt, fill: rgb(color-graphite), date-parts.join(", "))
              }
            },
            status-badge(acc.at("status", default: "")),
          )
        }
      )
    }
  }
}

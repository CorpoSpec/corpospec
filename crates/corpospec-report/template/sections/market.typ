// Market section — TAM/SAM/SOM visualization, GTM strategy, pricing
#import "../theme.typ": *
#import "@preview/cetz:0.4.2"

#let render-market() = {
  let market = data.at("market", default: (:))
  let sizing = market.at("sizing", default: none)
  let gtm = market.at("gtm_strategy", default: none)

  if market.len() == 0 { return }
  section-heading("Market")

  // --- TAM / SAM / SOM ---
  if sizing != none {
    subsection-heading("Market Sizing")

    if sizing.at("name", default: none) != none {
      text(size: 9pt, weight: 500, sizing.at("name", default: ""))
      v(2pt)
    }
    if sizing.at("description", default: none) != none {
      text(size: 7.5pt, fill: rgb(color-graphite), sizing.at("description", default: ""))
      v(6pt)
    }

    let currency = sizing.at("currency", default: entity-currency)
    let tam = sizing.at("tam", default: (:))
    let sam = sizing.at("sam", default: (:))
    let som = sizing.at("som", default: (:))

    // `value` is a `MarketValue { amount, unit }` in the current schema. Older data (and legacy test fixtures) may still store a
    // bare float; handle both.
    let extract-amount(v) = {
      if type(v) == dictionary {
        float(v.at("amount", default: 1))
      } else {
        float(v)
      }
    }
    let tam-v = extract-amount(tam.at("value", default: 1))
    let sam-v = extract-amount(sam.at("value", default: 1))
    let som-v = extract-amount(som.at("value", default: 1))

    // Concentric circles + TAM card side by side
    grid(
      columns: (55%, 45%),
      column-gutter: 16pt,
      {
        // TAM/SAM/SOM nested circles using CeTZ
        align(center,
          cetz.canvas(length: 1pt, {
            import cetz.draw: *
            let max-r = 90
            let tam-r = max-r
            let sam-r = max-r * calc.sqrt(sam-v / tam-v)
            let som-r = max-r * calc.sqrt(som-v / tam-v)

            circle((0, 0), radius: tam-r, fill: rgb(color-steel).lighten(75%), stroke: 1pt + rgb(color-steel))
            circle((0, 0), radius: sam-r, fill: rgb(color-cyan).lighten(60%), stroke: 1pt + rgb(color-cyan))
            circle((0, 0), radius: som-r, fill: rgb(color-amber).lighten(30%), stroke: 1pt + rgb(color-amber))

            content((0, tam-r - 14), text(size: 9pt, weight: 600, fill: rgb(color-steel), "TAM"))
            content((0, tam-r - 26), text(size: 8pt, fill: rgb(color-steel), "$" + fmt-compact(tam-v)))
            if sam-r > 30 {
              content((0, sam-r - 12), text(size: 9pt, weight: 600, fill: rgb(color-cyan).darken(30%), "SAM"))
              content((0, sam-r - 24), text(size: 8pt, fill: rgb(color-cyan).darken(30%), "$" + fmt-compact(sam-v)))
            }
            content((0, 8), text(size: 9pt, weight: 700, fill: rgb(color-ink), "SOM"))
            content((0, -6), text(size: 8pt, weight: 600, fill: rgb(color-ink), "$" + fmt-compact(som-v)))
          })
        )
      },
      {
        // TAM card next to circles
        v(8pt)
        block(width: 100%, inset: 8pt, radius: 4pt, fill: rgb(color-ghost), stroke: 0.5pt + rgb(color-mist), {
          text(size: 7.5pt, weight: 600, fill: rgb(color-steel), "TOTAL ADDRESSABLE MARKET")
          linebreak()
          text(size: 20pt, weight: 700, fill: rgb(color-ink), "$" + fmt-compact(tam-v))
          if tam.at("methodology", default: none) != none {
            v(2pt)
            text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "Methodology: ")
            text(size: 7.5pt, fill: rgb(color-graphite), str(tam.at("methodology", default: "")).replace("\n", " ").trim())
          }
          if tam.at("description", default: none) != none {
            v(2pt)
            text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "Description: ")
            text(size: 7.5pt, fill: rgb(color-graphite), str(tam.at("description", default: "")).replace("\n", " ").trim())
          }
        })
      },
    )

    v(4pt)

    // SAM and SOM full width below
    grid(
      columns: (1fr, 1fr),
      column-gutter: 8pt,
      block(width: 100%, inset: 8pt, radius: 4pt, fill: rgb(color-ghost), stroke: 0.5pt + rgb(color-mist), {
        text(size: 7.5pt, weight: 600, fill: rgb(color-cyan).darken(20%), "SERVICEABLE ADDRESSABLE MARKET")
        linebreak()
        text(size: 18pt, weight: 700, fill: rgb(color-ink), "$" + fmt-compact(sam-v))
        if sam.at("methodology", default: none) != none {
          v(2pt)
          text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "Methodology: ")
          text(size: 7.5pt, fill: rgb(color-graphite), str(sam.at("methodology", default: "")).replace("\n", " ").trim())
        }
        if sam.at("description", default: none) != none {
          v(2pt)
          text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "Description: ")
          text(size: 7.5pt, fill: rgb(color-graphite), str(sam.at("description", default: "")).replace("\n", " ").trim())
        }
      }),
      block(width: 100%, inset: 8pt, radius: 4pt, fill: rgb(color-ghost), stroke: 0.5pt + rgb(color-mist), {
        text(size: 7.5pt, weight: 600, fill: rgb(color-amber).darken(10%), "SERVICEABLE OBTAINABLE MARKET")
        linebreak()
        text(size: 18pt, weight: 700, fill: rgb(color-ink), "$" + fmt-compact(som-v))
        if som.at("methodology", default: none) != none {
          v(2pt)
          text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "Methodology: ")
          text(size: 7.5pt, fill: rgb(color-graphite), str(som.at("methodology", default: "")).replace("\n", " ").trim())
        }
        if som.at("description", default: none) != none {
          v(2pt)
          text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "Description: ")
          text(size: 7.5pt, fill: rgb(color-graphite), str(som.at("description", default: "")).replace("\n", " ").trim())
        }
      }),
    )

    if sizing.at("as_of", default: none) != none {
      v(4pt)
      text(size: 8pt, fill: rgb(color-graphite), "As of " + sizing.at("as_of", default: ""))
    }
  }

  // --- GTM Strategy ---
  if gtm != none {
    v(16pt)
    subsection-heading("Go-to-Market Strategy")

    // Overview
    grid(
      columns: (1fr, 1fr),
      column-gutter: 16pt,
      row-gutter: 8pt,
      {
        label-value("Model", gtm.at("model", default: ""))
      },
      {
        let channels = gtm.at("primary_channels", default: ())
        if channels.len() > 0 {
          label-value("Primary Channels", channels.join(", "))
        } else if gtm.at("primary_channel", default: none) != none {
          label-value("Primary Channel", gtm.at("primary_channel", default: ""))
        }
      },
    )

    if gtm.at("description", default: none) != none {
      v(8pt)
      text(size: 10pt, gtm.at("description", default: ""))
    }

    // Secondary channels
    let sec = gtm.at("secondary_channels", default: ())
    if sec.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Secondary Channels: ")
      text(size: 9pt, sec.join(", "))
    }

    // Target segment
    let seg = gtm.at("target_segment", default: none)
    if seg != none {
      v(8pt)
      subsection-heading("Target Segment")

      table(
        columns: (120pt, 1fr),
        stroke: none,
        inset: (x: 8pt, y: 4pt),
        ..{
          let rows = ()
          if seg.at("description", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Description"))
            rows.push(text(size: 9pt, str(seg.at("description", default: ""))))
          }
          if seg.at("geography", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Geography"))
            rows.push(text(size: 9pt, str(seg.at("geography", default: ""))))
          }
          if seg.at("company_stage", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Company Stage"))
            rows.push(text(size: 9pt, str(seg.at("company_stage", default: ""))))
          }
          if seg.at("vertical_phase_1", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Vertical Phase 1"))
            rows.push(text(size: 9pt, str(seg.at("vertical_phase_1", default: ""))))
          }
          if seg.at("vertical_phase_2", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Vertical Phase 2"))
            rows.push(text(size: 9pt, str(seg.at("vertical_phase_2", default: ""))))
          }
          let co-icps = seg.at("co_primary_icp_references", default: ())
          if co-icps.len() > 0 {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Co-Primary ICPs"))
            rows.push({
              for (j, ref) in co-icps.enumerate() {
                if j > 0 { text(size: 9pt, ", ") }
                pathref(str(ref))
              }
            })
          }
          if seg.at("icp_reference", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "ICP Reference"))
            rows.push(pathref(str(seg.at("icp_reference", default: ""))))
          }
          if seg.at("secondary_icp_reference", default: none) != none {
            rows.push(text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Secondary ICP"))
            rows.push(pathref(str(seg.at("secondary_icp_reference", default: ""))))
          }
          rows
        }
      )
    }

    // Pricing
    let pricing = gtm.at("pricing", default: none)
    if pricing != none {
      v(8pt)
      subsection-heading("Pricing")

      if pricing.at("model", default: none) != none {
        text(size: 9pt, weight: 500, "Model: ")
        text(size: 9pt, str(pricing.at("model", default: "")))
        v(4pt)
      }
      if pricing.at("target_arr_per_customer", default: none) != none {
        text(size: 9pt, weight: 500, "Target ARR/Customer: ")
        text(size: 9pt, fmt-currency(pricing.at("target_arr_per_customer", default: 0)))
        v(4pt)
      }
      if pricing.at("pricing_rationale", default: none) != none {
        text(size: 9pt, fill: rgb(color-graphite), pricing.at("pricing_rationale", default: ""))
        v(4pt)
      }
      if pricing.at("structure", default: none) != none {
        text(size: 9pt, weight: 500, "Structure: ")
        text(size: 9pt, str(pricing.at("structure", default: "")))
        v(4pt)
      }
      if pricing.at("base_price_monthly", default: none) != none {
        text(size: 9pt, weight: 500, "Base price: ")
        text(size: 9pt, fmt-currency(pricing.at("base_price_monthly", default: 0)) + "/mo")
        v(4pt)
      }
      if pricing.at("pricing_direction", default: none) != none {
        text(size: 9pt, fill: rgb(color-graphite), "Direction: " + str(pricing.at("pricing_direction", default: "")))
        v(4pt)
      }

      // Tiers
      let tiers = pricing.at("tiers", default: ())
      if tiers.len() > 0 {
        v(4pt)
        table(
          columns: (1fr, auto, 1fr),
          inset: 8pt,
          stroke: 0.5pt + rgb(color-mist),
          fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
          table.header(
            text(weight: 600, size: 8pt, "TIER"),
            text(weight: 600, size: 8pt, "PRICE"),
            text(weight: 600, size: 8pt, "SCOPE / NOTES"),
          ),
          ..for tier in tiers {
            let price = if tier.at("price_monthly", default: none) != none {
              fmt-currency(tier.at("price_monthly", default: 0)) + "/mo"
            } else { "Custom" }
            let notes-parts = ()
            if tier.at("scope", default: none) != none { notes-parts.push(str(tier.at("scope", default: ""))) }
            if tier.at("note", default: none) != none { notes-parts.push(str(tier.at("note", default: ""))) }
            if tier.at("employee_access", default: none) != none { notes-parts.push("Employee access: " + to-str(tier.at("employee_access", default: false))) }
            if tier.at("cost_markup", default: none) != none { notes-parts.push("Cost markup: " + str(tier.at("cost_markup", default: ""))) }
            (
              text(size: 9pt, weight: 500, tier.at("name", default: "")),
              text(size: 9pt, price),
              text(size: 9pt, fill: rgb(color-graphite), notes-parts.join(" | ")),
            )
          }
        )
      }

      // Free/Paid tier descriptions
      if pricing.at("free_tier", default: none) != none {
        v(4pt)
        text(size: 9pt, weight: 500, "Free Tier: ")
        text(size: 9pt, str(pricing.at("free_tier", default: "")))
      }
      if pricing.at("paid_tier", default: none) != none {
        linebreak()
        text(size: 9pt, weight: 500, "Paid Tier: ")
        text(size: 9pt, str(pricing.at("paid_tier", default: "")))
      }

      // Discount programs
      let discounts = pricing.at("discount_programs", default: ())
      if discounts.len() > 0 {
        v(8pt)
        text(size: 9pt, weight: 500, "Discount Programs:")
        for d in discounts {
          linebreak()
          text(size: 9pt, sym.bullet + " " + d.at("name", default: ""))
          if d.at("description", default: none) != none {
            text(size: 9pt, fill: rgb(color-graphite), " — " + d.at("description", default: ""))
          }
        }
      }
    }

    // Usage-based pricing
    let eup = if pricing != none { pricing.at("usage_based_pricing", default: none) } else { none }
    if eup != none {
      v(8pt)
      text(size: 9pt, weight: 600, "Usage-Based Pricing")
      v(4pt)
      let eup-parts = ()
      if eup.at("model", default: none) != none { eup-parts.push("Model: " + str(eup.at("model", default: ""))) }
      if eup.at("unit", default: none) != none { eup-parts.push("Unit: " + str(eup.at("unit", default: ""))) }
      if eup.at("billing", default: none) != none { eup-parts.push("Billing: " + str(eup.at("billing", default: ""))) }
      if eup-parts.len() > 0 { text(size: 9pt, eup-parts.join(" | ")) }
      if eup.at("description", default: none) != none {
        v(2pt)
        text(size: 8pt, fill: rgb(color-graphite), str(eup.at("description", default: "")))
      }
      if eup.at("margin_strategy", default: none) != none {
        v(2pt)
        text(size: 8pt, fill: rgb(color-graphite), "Margin strategy: " + str(eup.at("margin_strategy", default: "")))
      }
      if eup.at("margin_target_longterm", default: none) != none {
        h(12pt)
        text(size: 8pt, fill: rgb(color-graphite), "Long-term target: " + str(int(float(eup.at("margin_target_longterm", default: 0)) * 100)) + "%")
      }
    }

    // Discovery channels
    let disc = gtm.at("discovery_channels", default: none)
    if disc != none {
      v(8pt)
      subsection-heading("Discovery Channels")
      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        fill: rgb(color-ghost),
        stroke: 0.5pt + rgb(color-mist),
        {
          if disc.at("model", default: none) != none {
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "MODEL")
            h(8pt)
            text(size: 8pt, str(disc.at("model", default: "")))
            v(4pt)
          }
          let community = disc.at("community", default: ())
          if community.len() > 0 {
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "COMMUNITY")
            h(8pt)
            text(size: 8pt, fill: rgb(color-steel), community.join(", "))
            v(3pt)
          }
          let cont = disc.at("content", default: ())
          if cont.len() > 0 {
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "CONTENT")
            h(8pt)
            text(size: 8pt, fill: rgb(color-steel), cont.join(", "))
            v(3pt)
          }
          let partnership = disc.at("partnership", default: none)
          if partnership != none {
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "PARTNERSHIP")
            if partnership.at("description", default: none) != none {
              h(8pt)
              text(size: 8pt, fill: rgb(color-steel), str(partnership.at("description", default: "")).replace("\n", " ").trim())
            }
            let mechanisms = partnership.at("mechanism", default: ())
            if mechanisms.len() > 0 {
              v(2pt)
              text(size: 8pt, weight: 500, fill: rgb(color-graphite), "Mechanisms: ")
              text(size: 8pt, fill: rgb(color-steel), mechanisms.join(", "))
            }
          }
        }
      )
    }

    // Monetization reference
    if gtm.at("monetization", default: none) != none {
      v(4pt)
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Monetization: ")
      pathref(str(gtm.at("monetization", default: "")))
    }

    // Viral mechanics
    let viral = gtm.at("viral_mechanics", default: none)
    if viral != none {
      v(12pt)
      subsection-heading("Viral Mechanics")
      if viral.at("k_factor_target", default: none) != none {
        label-value("K-Factor Target", str(viral.at("k_factor_target", default: "")))
      }
      let loops = viral.at("viral_loops", default: ())
      if loops.len() > 0 {
        v(4pt)
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Viral Loops")
        v(2pt)
        for item in loops {
          text(size: 9pt, "- " + str(item))
          linebreak()
        }
      }
      let inv = viral.at("invite_mechanics", default: ())
      if inv.len() > 0 {
        v(4pt)
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Invite Mechanics")
        v(2pt)
        for item in inv {
          text(size: 9pt, "- " + str(item))
          linebreak()
        }
      }
    }

    // Growth funnel
    let funnel = gtm.at("funnel", default: none)
    if funnel != none {
      let stages = funnel.at("stages", default: ())
      if stages.len() > 0 {
        v(12pt)
        subsection-heading("Growth Funnel")
        table(
          columns: (1fr, 2fr, auto),
          inset: 8pt,
          stroke: 0.5pt + rgb(color-mist),
          fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
          table.header(
            text(weight: 600, size: 8pt, "STAGE"),
            text(weight: 600, size: 8pt, "DESCRIPTION"),
            text(weight: 600, size: 8pt, "CONVERSION TARGET"),
          ),
          ..for stage in stages {
            (
              text(size: 9pt, weight: 500, stage.at("name", default: "")),
              text(size: 9pt, str(stage.at("description", default: "--"))),
              text(size: 9pt, if stage.at("conversion_target", default: none) != none {
                str(calc.round(float(stage.at("conversion_target", default: 0)) * 100, digits: 0)) + "%"
              } else { "--" }),
            )
          }
        )
      }
    }

    if gtm.at("as_of", default: none) != none {
      v(4pt)
      text(size: 8pt, fill: rgb(color-graphite), "As of " + str(gtm.at("as_of", default: "")))
    }
  }

  // --- Monetization ---
  let monetizations = market.at("monetizations", default: ())
  if monetizations.len() > 0 {
    v(16pt)
    subsection-heading("Monetization")

    for mon in monetizations {
      anchor(mon.at("id", default: ""))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          // Header
          grid(
            columns: (1fr, auto),
            column-gutter: 8pt,
            text(size: 10pt, weight: 600, mon.at("name", default: mon.at("id", default: ""))),
            status-badge(mon.at("model", default: "")),
          )

          if mon.at("description", default: none) != none {
            v(4pt)
            text(size: 9pt, str(mon.at("description", default: "")))
          }

          // Ad strategy
          let ads = mon.at("ad_strategy", default: none)
          if ads != none {
            v(6pt)
            text(size: 9pt, weight: 600, "Ad Strategy")
            v(2pt)
            let networks = ads.at("networks", default: ())
            if networks.len() > 0 {
              text(size: 8pt, weight: 500, fill: rgb(color-graphite), "Networks: ")
              text(size: 8pt, networks.join(", "))
              v(2pt)
            }
            let placements = ads.at("placements", default: ())
            if placements.len() > 0 {
              table(
                columns: (auto, 1fr),
                inset: 6pt,
                stroke: 0.5pt + rgb(color-mist),
                fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
                table.header(
                  text(weight: 600, size: 7pt, "FORMAT"),
                  text(weight: 600, size: 7pt, "LOCATION"),
                ),
                ..for pl in placements {
                  (
                    status-badge(pl.at("format", default: "")),
                    text(size: 8pt, str(pl.at("location", default: "--"))),
                  )
                }
              )
            }
            if ads.at("cpm_target", default: none) != none {
              let cpm = ads.at("cpm_target", default: (:))
              v(2pt)
              text(size: 8pt, weight: 500, fill: rgb(color-graphite), "CPM Target: ")
              text(size: 8pt, str(cpm.at("amount", default: 0)) + " " + str(cpm.at("currency", default: "")))
            }
            if ads.at("fill_rate_target", default: none) != none {
              h(12pt)
              text(size: 8pt, weight: 500, fill: rgb(color-graphite), "Fill Rate: ")
              text(size: 8pt, str(calc.round(float(ads.at("fill_rate_target", default: 0)) * 100, digits: 0)) + "%")
            }
          }

          // Referral program
          let ref-prog = mon.at("referral_program", default: none)
          if ref-prog != none {
            v(6pt)
            text(size: 9pt, weight: 600, "Referral Program")
            if ref-prog.at("trigger", default: none) != none {
              v(2pt)
              text(size: 8pt, weight: 500, fill: rgb(color-graphite), "Trigger: ")
              text(size: 8pt, str(ref-prog.at("trigger", default: "")))
            }
            if ref-prog.at("tracking_method", default: none) != none {
              v(2pt)
              text(size: 8pt, weight: 500, fill: rgb(color-graphite), "Tracking: ")
              text(size: 8pt, str(ref-prog.at("tracking_method", default: "")))
            }
            let tiers = ref-prog.at("tiers", default: ())
            if tiers.len() > 0 {
              v(2pt)
              // Reward serialises FLAT: `RewardKind` is internally tagged
              // on `kind` and `Reward` carries it as `#[serde(flatten)]`, so the
              // discriminator and every variant field sit at the top level —
              //   { kind: "cash", amount: 25, currency: "EUR", duration_days, description }
              // — not nested under a `kind` object. The previous version read
              // `r.kind.kind`, which indexes into a *string* and made typst fail
              // with "expected integer, found string", breaking the whole ACME
              // briefing render. `kind` values are kebab-case.
              let reward-summary(r) = {
                if type(r) == str {
                  // Back-compat: older data still stores a bare prose string.
                  return r
                }
                let k = str(r.at("kind", default: ""))
                let desc = r.at("description", default: none)
                if desc != none { return str(desc) }
                let percent = r.at("percent", default: none)
                if percent != none { return k + " (" + str(percent) + "%)" }
                let amount = r.at("amount", default: none)
                let currency = r.at("currency", default: none)
                if amount != none and currency != none {
                  return k + " (" + str(amount) + " " + str(currency) + ")"
                }
                let label = r.at("label", default: none)
                if label != none { return k + " (" + str(label) + ")" }
                return k
              }
              let reward-days(r) = {
                if type(r) == str { return "--" }
                let d = r.at("duration_days", default: none)
                if d == none { return "--" }
                return str(d)
              }
              table(
                columns: (auto, 1fr, auto),
                inset: 6pt,
                stroke: 0.5pt + rgb(color-mist),
                fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
                table.header(
                  text(weight: 600, size: 7pt, "THRESHOLD"),
                  text(weight: 600, size: 7pt, "REWARD"),
                  text(weight: 600, size: 7pt, "DAYS"),
                ),
                ..for tier in tiers {
                  (
                    text(size: 8pt, weight: 500, str(tier.at("threshold", default: ""))),
                    text(size: 8pt, reward-summary(tier.at("reward", default: ""))),
                    text(size: 8pt, reward-days(tier.at("reward", default: ""))),
                  )
                }
              )
            }
          }

          // Related decisions
          let rel = mon.at("related_decisions", default: ())
          if rel.len() > 0 {
            v(4pt)
            text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
            for (j, r) in rel.enumerate() {
              if j > 0 { text(size: 8pt, ", ") }
              pathref(str(r))
            }
          }
        }
      )
    }
  }

  // --- Campaigns ---
  let campaigns = market.at("campaigns", default: ())
  if campaigns.len() > 0 {
    v(16pt)
    subsection-heading("Campaigns")

    for campaign in campaigns {
      block(
        width: 100%,
        inset: 12pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          // Header
          grid(
            columns: (1fr, auto, auto),
            column-gutter: 8pt,
            text(size: 11pt, weight: 600, campaign.at("name", default: "")),
            status-badge(campaign.at("status", default: "")),
            if campaign.at("type", default: none) != none {
              box(
                inset: (x: 6pt, y: 2pt),
                radius: 3pt,
                fill: rgb(color-cyan).lighten(85%),
                text(size: 8pt, weight: 600, fill: rgb(color-cyan).darken(20%), upper(str(campaign.at("type", default: ""))))
              )
            },
          )

          // Description
          if campaign.at("description", default: none) != none {
            v(4pt)
            text(size: 9pt, fill: rgb(color-steel), str(campaign.at("description", default: "")).replace("\n", " ").trim())
          }

          // Objective
          if campaign.at("objective", default: none) != none {
            v(4pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Objective: ")
            text(size: 9pt, str(campaign.at("objective", default: "")).replace("\n", " ").trim())
          }

          // Eligibility
          let elig = campaign.at("eligibility", default: none)
          if elig != none {
            v(4pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Eligibility")
            let criteria = elig.at("criteria", default: ())
            if criteria.len() > 0 {
              for c in criteria {
                linebreak()
                text(size: 8pt, fill: rgb(color-steel), sym.bullet + " " + str(c))
              }
            }
            if elig.at("admission", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), "Admission: ")
              text(size: 8pt, str(elig.at("admission", default: "")))
            }
            if elig.at("capacity", default: none) != none {
              h(12pt)
              text(size: 8pt, fill: rgb(color-graphite), "Capacity: ")
              text(size: 8pt, str(elig.at("capacity", default: "")))
            }
          }

          // Budget
          let budget = campaign.at("budget", default: none)
          if budget != none {
            v(4pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Budget: ")
            if budget.at("monthly", default: none) != none {
              text(size: 9pt,
                fmt-currency(int(float(budget.at("monthly", default: 0))), currency: budget.at("currency", default: entity-currency)) + "/mo")
            }
            if budget.at("cost_per_acquisition", default: none) != none {
              h(12pt)
              text(size: 8pt, fill: rgb(color-graphite), "CPA: ")
              text(size: 9pt,
                fmt-currency(int(float(budget.at("cost_per_acquisition", default: 0))), currency: budget.at("currency", default: entity-currency)))
            }
            if budget.at("description", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-steel), str(budget.at("description", default: "")).replace("\n", " ").trim())
            }
          }

          // Budget total
          if budget != none and budget.at("total", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Total budget: ")
            text(size: 9pt, fmt-currency(int(float(budget.at("total", default: 0))), currency: budget.at("currency", default: entity-currency)))
          }

          // Duration & delivery
          if campaign.at("duration_months", default: none) != none {
            v(4pt)
            text(size: 8pt, fill: rgb(color-graphite), "Duration: ")
            text(size: 9pt, str(campaign.at("duration_months", default: "")) + " months")
          }
          if campaign.at("delivery_mechanism", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Delivery: ")
            text(size: 8pt, fill: rgb(color-steel), str(campaign.at("delivery_mechanism", default: "")).replace("\n", " ").trim())
          }

          // Related decisions
          let rel = campaign.at("related_decisions", default: ())
          if rel.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
            for (j, r) in rel.enumerate() {
              if j > 0 { text(size: 8pt, ", ") }
              pathref(str(r))
            }
          }
        }
      )
    }
  }

  // --- Services Pricing ---
  let svc = market.at("services_pricing", default: none)
  if svc != none {
    v(16pt)
    subsection-heading("Professional Services")

    if svc.at("description", default: none) != none {
      text(size: 9pt, fill: rgb(color-graphite), str(svc.at("description", default: "")).replace("\n", " ").trim())
      v(8pt)
    }

    let services = svc.at("services", default: ())
    if services.len() > 0 {
      table(
        columns: (1fr, auto, auto, auto),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "SERVICE"),
          text(weight: 600, size: 8pt, "DAY RATE"),
          text(weight: 600, size: 8pt, "MODEL"),
          text(weight: 600, size: 8pt, "DURATION"),
        ),
        ..for s in services {
          let rate = s.at("day_rate", default: none)
          let rate-str = if rate != none {
            let r-min = int(float(rate.at("min", default: 0)))
            let r-max = int(float(rate.at("max", default: 0)))
            let r-cur = rate.at("currency", default: entity-currency)
            if r-min == r-max { fmt-currency(r-min, currency: r-cur) }
            else { fmt-currency(r-min, currency: r-cur) + " \u{2013} " + fmt-currency(r-max, currency: r-cur) }
          } else { "--" }
          (
            {
              text(size: 9pt, weight: 500, s.at("name", default: ""))
              if s.at("description", default: none) != none {
                linebreak()
                text(size: 8pt, fill: rgb(color-graphite), str(s.at("description", default: "")).replace("\n", " ").trim())
              }
            },
            text(size: 9pt, rate-str),
            text(size: 9pt, str(s.at("engagement_model", default: "--"))),
            text(size: 8pt, fill: rgb(color-graphite), str(s.at("typical_duration", default: "--"))),
          )
        }
      )
    }

    if svc.at("nrr_classification", default: none) != none {
      v(4pt)
      text(size: 8pt, fill: rgb(color-graphite), "NRR classification: " + str(svc.at("nrr_classification", default: "")))
    }

    let cap = svc.at("capacity_constraints", default: none)
    if cap != none {
      v(4pt)
      if cap.at("description", default: none) != none {
        text(size: 8pt, fill: rgb(color-graphite), str(cap.at("description", default: "")).replace("\n", " ").trim())
      }
      if cap.at("max_concurrent_engagements", default: none) != none {
        linebreak()
        text(size: 8pt, fill: rgb(color-graphite), "Max concurrent: " + str(cap.at("max_concurrent_engagements", default: "")))
      }
      if cap.at("staffing_reference", default: none) != none {
        linebreak()
        text(size: 8pt, fill: rgb(color-graphite), "Staffing Ref: ")
        pathref(str(cap.at("staffing_reference", default: "")))
      }
    }

    let svc-rel = svc.at("related_decisions", default: ())
    if svc-rel.len() > 0 {
      v(4pt)
      text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
      for (j, r) in svc-rel.enumerate() {
        if j > 0 { text(size: 8pt, ", ") }
        pathref(str(r))
      }
    }
  }

  // --- ICP Profiles ---
  let icps = market.at("icps", default: ())
  if icps.len() > 0 {
    v(16pt)
    subsection-heading("Ideal Customer Profiles")

    for icp in icps {
      anchor(icp.at("id", default: ""))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 6pt,
        breakable: true,
        {
          // Header
          grid(
            columns: (1fr, auto, auto),
            column-gutter: 8pt,
            text(size: 10pt, weight: 600, icp.at("name", default: "")),
            if icp.at("priority", default: none) != none {
              box(
                inset: (x: 6pt, y: 2pt),
                radius: 3pt,
                fill: rgb(color-cyan).lighten(85%),
                text(size: 8pt, weight: 600, fill: rgb(color-cyan).darken(20%), upper(str(icp.at("priority", default: ""))))
              )
            },
            if icp.at("status", default: none) != none {
              status-badge(icp.at("status", default: ""))
            },
          )

          // Metadata line
          let meta = ()
          if icp.at("as_of", default: none) != none { meta.push("As of " + str(icp.at("as_of", default: ""))) }
          if icp.at("inherits_from", default: none) != none { meta.push("Inherits: " + str(icp.at("inherits_from", default: ""))) }
          if meta.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), meta.join(" | "))
          }
          if icp.at("inheritance_note", default: none) != none {
            linebreak()
            text(size: 8pt, fill: rgb(color-graphite), str(icp.at("inheritance_note", default: "")))
          }

          // Description
          if icp.at("description", default: none) != none {
            v(3pt)
            text(size: 8pt, fill: rgb(color-steel), str(icp.at("description", default: "")).replace("\n", " ").trim())
          }
          if icp.at("rationale", default: none) != none {
            v(2pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Rationale: ")
            text(size: 8pt, fill: rgb(color-graphite), str(icp.at("rationale", default: "")).replace("\n", " ").trim())
          }
          if icp.at("notes", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), str(icp.at("notes", default: "")).replace("\n", " ").trim())
          }
          if icp.at("market_sizing_note", default: none) != none {
            v(2pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Market Sizing: ")
            text(size: 8pt, fill: rgb(color-graphite), str(icp.at("market_sizing_note", default: "")).replace("\n", " ").trim())
          }

          // Geography + Stage + Vertical — compact two-column layout
          let geo = icp.at("geography", default: none)
          let sr = icp.at("stage_range", default: none)
          let vert = icp.at("vertical", default: none)
          if geo != none or sr != none or vert != none {
            v(3pt)
            grid(
              columns: (1fr, 1fr),
              column-gutter: 10pt,
              row-gutter: 2pt,
              {
                if geo != none {
                  text(size: 8pt, weight: 600, fill: rgb(color-graphite), "GEOGRAPHY")
                  linebreak()
                  text(size: 8pt, weight: 500, "Primary: ")
                  text(size: 8pt, geo.at("primary", default: ""))
                  if geo.at("secondary", default: none) != none {
                    text(size: 8pt, " | Secondary: " + str(geo.at("secondary", default: "")))
                  }
                  if geo.at("rationale", default: none) != none {
                    linebreak()
                    text(size: 7pt, fill: rgb(color-graphite), str(geo.at("rationale", default: "")))
                  }
                  v(2pt)
                }
                if sr != none {
                  text(size: 8pt, weight: 600, fill: rgb(color-graphite), "STAGE RANGE")
                  h(6pt)
                  text(size: 8pt, sr.at("start", default: "") + " \u{2013} " + sr.at("end", default: ""))
                  if sr.at("rationale", default: none) != none {
                    linebreak()
                    text(size: 7pt, fill: rgb(color-graphite), str(sr.at("rationale", default: "")))
                  }
                }
              },
              {
                if vert != none {
                  text(size: 8pt, weight: 600, fill: rgb(color-graphite), "VERTICAL")
                  linebreak()
                  text(size: 8pt, weight: 500, "Phase 1: ")
                  text(size: 8pt, vert.at("phase_1", default: ""))
                  if vert.at("phase_1_rationale", default: none) != none {
                    text(size: 7pt, fill: rgb(color-graphite), " — " + str(vert.at("phase_1_rationale", default: "")))
                  }
                  if vert.at("phase_2", default: none) != none {
                    linebreak()
                    text(size: 8pt, weight: 500, "Phase 2: ")
                    text(size: 8pt, str(vert.at("phase_2", default: "")))
                    if vert.at("phase_2_rationale", default: none) != none {
                      text(size: 7pt, fill: rgb(color-graphite), " — " + str(vert.at("phase_2_rationale", default: "")))
                    }
                  }
                  if vert.at("phase_2_trigger", default: none) != none {
                    linebreak()
                    text(size: 7pt, fill: rgb(color-graphite), "Trigger: " + str(vert.at("phase_2_trigger", default: "")))
                  }
                }
              },
            )
          }

          // Pain point (singular or layered)
          let pain = icp.at("pain_point", default: none)
          let pain-points = icp.at("pain_points", default: none)
          let pp = if pain != none { pain } else { pain-points }
          if pp != none {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "PAIN POINTS")
            linebreak()
            text(size: 8pt, weight: 600, "Primary: ")
            text(size: 8pt, str(pp.at("primary", default: "")))
            if pp.at("description", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-steel), str(pp.at("description", default: "")).replace("\n", " ").trim())
            }
            if pp.at("secondary", default: none) != none {
              linebreak()
              text(size: 8pt, weight: 600, "Secondary: ")
              text(size: 8pt, str(pp.at("secondary", default: "")))
            }
            if pp.at("secondary_description", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-steel), str(pp.at("secondary_description", default: "")).replace("\n", " ").trim())
            }
            if pp.at("tertiary", default: none) != none {
              linebreak()
              text(size: 8pt, weight: 600, "Tertiary: ")
              text(size: 8pt, str(pp.at("tertiary", default: "")))
            }
            if pp.at("tertiary_description", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-steel), str(pp.at("tertiary_description", default: "")).replace("\n", " ").trim())
            }
            if pp.at("not_the_pain", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-amber), "Not the pain: " + str(pp.at("not_the_pain", default: "")))
            }
          }

          // Buying behavior (expanded)
          let buying = icp.at("buying_behavior", default: none)
          if buying != none {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "BUYING BEHAVIOR")
            if buying.at("decision_maker", default: none) != none {
              linebreak()
              text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Decision Maker: ")
              text(size: 8pt, str(buying.at("decision_maker", default: "")))
            }
            if buying.at("decision_process", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-steel), str(buying.at("decision_process", default: "")).replace("\n", " ").trim())
            }
            let comp-reqs = buying.at("compliance_requirements", default: ())
            if comp-reqs.len() > 0 {
              linebreak()
              text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Compliance: ")
              text(size: 8pt, fill: rgb(color-graphite), comp-reqs.join(", "))
            }
            if buying.at("compliance_note", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), str(buying.at("compliance_note", default: "")))
            }
            let budget = buying.at("budget", default: none)
            if budget != none {
              linebreak()
              text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Budget: ")
              if budget.at("willingness_to_pay", default: none) != none {
                text(size: 8pt, str(budget.at("willingness_to_pay", default: "")))
              }
              if budget.at("base_price", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " | Base: " + str(budget.at("base_price", default: "")))
              }
              if budget.at("enterprise_price", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " | Enterprise: " + str(budget.at("enterprise_price", default: "")))
              }
              if budget.at("pricing_note", default: none) != none {
                linebreak()
                text(size: 8pt, fill: rgb(color-graphite), str(budget.at("pricing_note", default: "")))
              }
            }
            let disc = buying.at("discovery_channels", default: none)
            if disc != none {
              v(3pt)
              block(
                width: 100%,
                inset: 6pt,
                radius: 3pt,
                fill: rgb(color-ghost),
                stroke: 0.5pt + rgb(color-mist),
                {
                  text(size: 8pt, weight: 600, fill: rgb(color-graphite), "DISCOVERY CHANNELS")
                  if disc.at("model", default: none) != none {
                    h(6pt)
                    text(size: 7pt, fill: rgb(color-graphite), "(" + str(disc.at("model", default: "")) + ")")
                  }
                  let ch-comm = disc.at("community", default: ())
                  if ch-comm.len() > 0 {
                    linebreak()
                    text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Community ")
                    text(size: 8pt, fill: rgb(color-steel), ch-comm.join(", "))
                  }
                  let ch-cont = disc.at("content", default: ())
                  if ch-cont.len() > 0 {
                    linebreak()
                    text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Content ")
                    text(size: 8pt, fill: rgb(color-steel), ch-cont.join(", "))
                  }
                  let ch-dir = disc.at("direct", default: ())
                  if ch-dir.len() > 0 {
                    linebreak()
                    text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Direct ")
                    text(size: 8pt, fill: rgb(color-steel), ch-dir.join(", "))
                  }
                  let ch-exec = disc.at("executive_network", default: ())
                  if ch-exec.len() > 0 {
                    linebreak()
                    text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Executive ")
                    text(size: 8pt, fill: rgb(color-steel), ch-exec.join(", "))
                  }
                  let ch-vc = disc.at("vc_portfolio", default: ())
                  if ch-vc.len() > 0 {
                    linebreak()
                    text(size: 8pt, weight: 600, fill: rgb(color-graphite), "VC Portfolio ")
                    text(size: 8pt, fill: rgb(color-steel), ch-vc.join(", "))
                  }
                  let pc = disc.at("partnership_channel", default: none)
                  if pc != none {
                    linebreak()
                    text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Partnership ")
                    if pc.at("description", default: none) != none {
                      text(size: 8pt, fill: rgb(color-steel), str(pc.at("description", default: "")))
                    }
                    let mech = pc.at("mechanism", default: ())
                    if mech.len() > 0 {
                      text(size: 7pt, fill: rgb(color-graphite), " [" + mech.join(", ") + "]")
                    }
                  }
                  if disc.at("awareness_to_conversion", default: none) != none {
                    linebreak()
                    text(size: 7pt, fill: rgb(color-graphite), "Awareness \u{2192} Conversion: " + str(disc.at("awareness_to_conversion", default: "")))
                  }
                }
              )
            }
          }

          // Anti-ICP
          let anti = icp.at("anti_icp", default: none)
          if anti != none {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-error), "ANTI-ICP")
            linebreak()
            text(size: 8pt, anti.at("description", default: ""))
            if anti.at("qualifying_criterion", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), "Qualifying criterion: " + str(anti.at("qualifying_criterion", default: "")))
            }
            let excl = anti.at("exclusions", default: ())
            if excl.len() > 0 {
              linebreak()
              text(size: 8pt, weight: 500, "Exclusions:")
              for e in excl {
                linebreak()
                text(size: 8pt, fill: rgb(color-error).lighten(20%), sym.bullet + " " + e.at("name", default: "") + ": ")
                text(size: 8pt, fill: rgb(color-steel), e.at("description", default: ""))
              }
            }
            let non-excl = anti.at("explicit_non_exclusions", default: ())
            if non-excl.len() > 0 {
              linebreak()
              text(size: 8pt, weight: 500, "Non-exclusions:")
              for ne in non-excl {
                linebreak()
                text(size: 8pt, fill: rgb(color-success), sym.bullet + " " + ne.at("name", default: "") + ": ")
                text(size: 8pt, fill: rgb(color-steel), ne.at("reason", default: ""))
              }
            }
          }

          // Overrides (for derived ICPs)
          let ov = icp.at("overrides", default: none)
          if ov != none {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "OVERRIDES")
            if ov.at("sub_segment", default: none) != none {
              linebreak()
              text(size: 8pt, "Sub-segment: " + str(ov.at("sub_segment", default: "")))
            }
            if ov.at("sub_segment_note", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), str(ov.at("sub_segment_note", default: "")))
            }
            if ov.at("budget_note", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), "Budget: " + str(ov.at("budget_note", default: "")))
            }
            let addl = ov.at("additional_needs", default: ())
            if addl.len() > 0 {
              linebreak()
              text(size: 8pt, weight: 500, "Additional needs:")
              for an in addl {
                linebreak()
                text(size: 8pt, sym.bullet + " " + an.at("name", default: "") + ": " + an.at("description", default: ""))
              }
            }
            let mot = ov.at("motivation", default: none)
            if mot != none {
              linebreak()
              text(size: 8pt, weight: 500, "Motivation: ")
              let mot-parts = ()
              if mot.at("primary", default: none) != none { mot-parts.push("Primary: " + str(mot.at("primary", default: ""))) }
              if mot.at("secondary", default: none) != none { mot-parts.push("Secondary: " + str(mot.at("secondary", default: ""))) }
              if mot.at("emotional", default: none) != none { mot-parts.push("Emotional: " + str(mot.at("emotional", default: ""))) }
              text(size: 8pt, mot-parts.join(" | "))
            }
            let pc = ov.at("prior_context", default: none)
            if pc != none {
              linebreak()
              text(size: 8pt, weight: 500, "Prior context: ")
              let pc-parts = ()
              if pc.at("prior_employer", default: none) != none { pc-parts.push(str(pc.at("prior_employer", default: ""))) }
              if pc.at("prior_role", default: none) != none { pc-parts.push(str(pc.at("prior_role", default: ""))) }
              if pc.at("layoff_context", default: none) != none { pc-parts.push(str(pc.at("layoff_context", default: ""))) }
              text(size: 8pt, pc-parts.join(" | "))
            }
          }

          // Sub-segments (expanded)
          let subs = icp.at("sub_segments", default: ())
          if type(subs) == array and subs.len() > 0 {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "SUB-SEGMENTS")
            for sub in subs {
              linebreak()
              text(size: 8pt, weight: 500, str(sub.at("name", default: "")))
              if sub.at("phase", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " (Phase " + str(sub.at("phase", default: "")) + ")")
              }
              if sub.at("phase_label", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " — " + str(sub.at("phase_label", default: "")))
              }
              if sub.at("description", default: none) != none {
                linebreak()
                text(size: 8pt, fill: rgb(color-steel), str(sub.at("description", default: "")).replace("\n", " ").trim())
              }
              let demo = sub.at("demographics", default: none)
              if demo != none {
                let d-parts = ()
                if demo.at("company_size", default: none) != none { d-parts.push("Size: " + str(demo.at("company_size", default: ""))) }
                if demo.at("age_range", default: none) != none { d-parts.push("Age: " + str(demo.at("age_range", default: ""))) }
                if demo.at("location", default: none) != none { d-parts.push("Location: " + str(demo.at("location", default: ""))) }
                if demo.at("prior_employer", default: none) != none { d-parts.push("Prior employer: " + str(demo.at("prior_employer", default: ""))) }
                if demo.at("prior_role", default: none) != none { d-parts.push("Prior role: " + str(demo.at("prior_role", default: ""))) }
                if d-parts.len() > 0 {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-graphite), "Demographics: " + d-parts.join(", "))
                }
              }
              let psych = sub.at("psychographics", default: none)
              if psych != none {
                let p-parts = ()
                if psych.at("motivation", default: none) != none { p-parts.push("Motivation: " + str(psych.at("motivation", default: ""))) }
                if psych.at("tool_adoption", default: none) != none { p-parts.push("Tool adoption: " + str(psych.at("tool_adoption", default: ""))) }
                if psych.at("risk_tolerance", default: none) != none { p-parts.push("Risk: " + str(psych.at("risk_tolerance", default: ""))) }
                if psych.at("conversion_note", default: none) != none { p-parts.push(str(psych.at("conversion_note", default: ""))) }
                if p-parts.len() > 0 {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-graphite), "Psychographics: " + p-parts.join(", "))
                }
              }
            }
          }

          // Value progression
          let vp = icp.at("value_progression", default: none)
          if vp != none and type(vp) == dictionary {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "VALUE PROGRESSION")
            for (stage, val) in vp.pairs() {
              if type(val) == dictionary {
                linebreak()
                text(size: 8pt, weight: 500, stage + ": ")
                text(size: 8pt, fill: rgb(color-steel), val.at("role", default: "") + " \u{2192} " + val.at("value", default: ""))
              }
            }
          }

          // BDR reference
          if icp.at("bdr_reference", default: none) != none {
            v(4pt)
            text(size: 8pt, fill: rgb(color-graphite), "BDR: ")
            pathref(str(icp.at("bdr_reference", default: "")))
          }

          // Additional discovery channels
          let dca = icp.at("discovery_channels_additional", default: ())
          if dca.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Additional channels: " + dca.join(", "))
          }

          // References
          let refs = icp.at("references", default: ())
          if refs.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "References: " + refs.join(", "))
          }
        }
      )
    }
  }

  // --- Competitor Landscape ---
  let competitors = market.at("competitors", default: ())
  if competitors.len() > 0 {
    v(16pt)
    subsection-heading("Competitor Landscape")

    // Summary table
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "COMPETITOR"),
        text(weight: 600, size: 8pt, "CATEGORY"),
        text(weight: 600, size: 8pt, "RELATIONSHIP"),
        text(weight: 600, size: 8pt, "LAYER"),
      ),
      ..for comp in competitors {
        (
          text(size: 9pt, weight: 500, comp.at("name", default: "")),
          text(size: 8pt, str(comp.at("category", default: "--"))),
          if comp.at("relationship", default: none) != none {
            status-badge(str(comp.at("relationship", default: "")))
          } else {
            text(size: 8pt, fill: rgb(color-silver), "--")
          },
          text(size: 9pt, str(comp.at("layer", default: "--"))),
        )
      }
    )

    v(8pt)

    // Truncate helper: cap long text to a maximum character count
    let truncate(s, max-len) = {
      let clean = str(s).replace("\n", " ").trim()
      if clean.len() > max-len { clean.slice(0, count: max-len) + "..." } else { clean }
    }

    // Compact detail cards — structured, visual, not walls of text
    for comp in competitors {
      anchor(comp.at("id", default: ""))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 6pt,
        breakable: true,
        {
          // Header row: Name | Category | Relationship badge
          grid(
            columns: (1fr, auto),
            column-gutter: 8pt,
            {
              text(size: 10pt, weight: 600, comp.at("name", default: ""))
              if comp.at("category", default: none) != none {
                h(8pt)
                text(size: 8pt, fill: rgb(color-graphite), str(comp.at("category", default: "")))
              }
            },
            if comp.at("relationship", default: none) != none {
              status-badge(str(comp.at("relationship", default: "")))
            },
          )

          // Threat-level badge + category-representative mark
          let threat = comp.at("threat_level", default: none)
          if threat != none {
            v(3pt)
            text(size: 8pt, weight: 600, fill: rgb(color-amber),
              "Threat: " + str(threat))
            if comp.at("category_representative", default: false) == true {
              text(size: 8pt, fill: rgb(color-cyan), " · category-representative")
            }
            linebreak()
          } else if comp.at("category_representative", default: false) == true {
            v(3pt)
            text(size: 8pt, fill: rgb(color-cyan), "Category-representative")
            linebreak()
          }

          // Why we win — one-sentence structural reason, renders before the
          // longer description.
          if comp.at("why_we_win", default: none) != none {
            v(3pt)
            text(size: 9pt, weight: 500, fill: rgb(color-ink),
              "Why we win: " + str(comp.at("why_we_win", default: "")))
          }

          // One-line description (truncated)
          if comp.at("description", default: none) != none {
            v(3pt)
            text(size: 9pt, fill: rgb(color-steel), truncate(comp.at("description", default: ""), 200))
          }

          // Compact metadata line
          v(4pt)
          let meta-parts = ()
          if comp.at("founded", default: none) != none { meta-parts.push("Founded: " + str(comp.at("founded", default: ""))) }
          if comp.at("headquarters", default: none) != none { meta-parts.push("HQ: " + str(comp.at("headquarters", default: ""))) }
          if comp.at("website", default: none) != none { meta-parts.push("Web: " + str(comp.at("website", default: ""))) }
          if comp.at("legal_name", default: none) != none { meta-parts.push("Legal: " + str(comp.at("legal_name", default: ""))) }
          if comp.at("status", default: none) != none { meta-parts.push("Status: " + str(comp.at("status", default: ""))) }
          if comp.at("team_size", default: none) != none { meta-parts.push("Team: " + str(comp.at("team_size", default: ""))) }
          if meta-parts.len() > 0 {
            text(size: 7pt, fill: rgb(color-graphite), meta-parts.join(" | "))
          }
          if comp.at("acquirer", default: none) != none {
            linebreak()
            text(size: 8pt, fill: rgb(color-amber), "Acquired by: " + str(comp.at("acquirer", default: "")))
            if comp.at("shutdown_date", default: none) != none {
              text(size: 8pt, fill: rgb(color-error), " | Shutdown: " + str(comp.at("shutdown_date", default: "")))
            }
          }

          // Two-column structured data: Product+Funding | Strengths+Weaknesses
          v(4pt)
          grid(
            columns: (1fr, 1fr),
            column-gutter: 12pt,
            {
              // Left column: Product & Funding
              let prod = comp.at("product", default: none)
              if prod != none {
                text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Product")
                let prod-parts = ()
                prod-parts.push("Stage: " + prod.at("stage", default: ""))
                if prod.at("architecture", default: none) != none { prod-parts.push("Arch: " + str(prod.at("architecture", default: ""))) }
                if prod.at("model", default: none) != none { prod-parts.push("Model: " + str(prod.at("model", default: ""))) }
                if prod.at("launch_date", default: none) != none { prod-parts.push("Launch: " + str(prod.at("launch_date", default: ""))) }
                linebreak()
                text(size: 7pt, fill: rgb(color-steel), prod-parts.join(" | "))
                // Boolean flags
                let bool-parts = ()
                if prod.at("open_source", default: none) != none { bool-parts.push("OSS: " + to-str(prod.at("open_source", default: false))) }
                if prod.at("open_standard", default: none) != none { bool-parts.push("Std: " + to-str(prod.at("open_standard", default: false))) }
                if bool-parts.len() > 0 {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-graphite), bool-parts.join(" | "))
                }
                if prod.at("ai_features", default: none) != none {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-graphite), "AI: " + truncate(prod.at("ai_features", default: ""), 60))
                }
                let feats = prod.at("features", default: ())
                if feats.len() > 0 {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-graphite), "Features: " + feats.slice(0, calc.min(feats.len(), 3)).join(", ") + if feats.len() > 3 { "..." } else { "" })
                }

                // Feature ratings as compact dot grid
                let fr = prod.at("feature_ratings", default: none)
                if fr != none and type(fr) == dictionary {
                  v(2pt)
                  text(size: 7pt, weight: 500, fill: rgb(color-graphite), "Feature Ratings")
                  linebreak()
                  // Abbreviation map for known dimensions
                  let abbrev(name) = {
                    if name == "ai_native_operations" or name == "ai-native-operations" { "AI" }
                    else if name == "company_as_code" or name == "company-as-code" { "CaC" }
                    else if name == "multi_pillar_coverage" or name == "multi-pillar-coverage" { "MPC" }
                    else if name == "open_standard" or name == "open-standard" { "Std" }
                    else if name == "voice_interface" or name == "voice-interface" { "Voice" }
                    else {
                      let parts = str(name).replace("-", "_").split("_")
                      parts.map(p => if p.len() > 0 { upper(p.first()) } else { "" }).join("")
                    }
                  }
                  // Render each dimension as: ABBR ●●●○ (filled = score, empty = 3 - score)
                  let rating-items = fr.pairs()
                  for (i, pair) in rating-items.enumerate() {
                    let (dim, score) = pair
                    let s = int(score)
                    let filled = range(s).map(_ => sym.circle.filled).join("")
                    let empty = range(3 - s).map(_ => sym.circle.stroked).join("")
                    if i > 0 { h(6pt) }
                    text(size: 6pt, weight: 600, fill: rgb(color-graphite), abbrev(dim))
                    h(2pt)
                    text(size: 6pt, fill: rgb(if s >= 2 { color-cyan } else if s == 1 { color-amber } else { color-silver }).darken(10%), filled + empty)
                  }
                }
                v(4pt)
              }

              let fund = comp.at("funding", default: none)
              if fund != none {
                text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Funding")
                let fund-parts = ()
                fund-parts.push(fund.at("stage", default: ""))
                if fund.at("total_raised", default: none) != none { fund-parts.push("Raised: " + fmt-compact(fund.at("total_raised", default: 0))) }
                if fund.at("arr", default: none) != none { fund-parts.push("ARR: " + fmt-compact(fund.at("arr", default: 0))) }
                if fund.at("valuation", default: none) != none { fund-parts.push("Val: " + fmt-compact(fund.at("valuation", default: 0))) }
                if fund.at("currency", default: none) != none { fund-parts.push(str(fund.at("currency", default: ""))) }
                linebreak()
                text(size: 7pt, fill: rgb(color-steel), fund-parts.join(" | "))
                if fund.at("arr_source", default: none) != none or fund.at("valuation_source", default: none) != none or fund.at("funding_source", default: none) != none {
                  let src-parts = ()
                  if fund.at("arr_source", default: none) != none { src-parts.push("ARR: " + str(fund.at("arr_source", default: ""))) }
                  if fund.at("valuation_source", default: none) != none { src-parts.push("Val: " + str(fund.at("valuation_source", default: ""))) }
                  if fund.at("funding_source", default: none) != none { src-parts.push(str(fund.at("funding_source", default: ""))) }
                  linebreak()
                  text(size: 6pt, fill: rgb(color-silver), "Source: " + src-parts.join(", "))
                }
                let ni = fund.at("notable_investors", default: none)
                if ni != none and type(ni) == array and ni.len() > 0 {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-graphite), "Investors: " + ni.slice(0, calc.min(ni.len(), 3)).join(", ") + if ni.len() > 3 { "..." } else { "" })
                }
                let lr = fund.at("last_round", default: none)
                if lr != none {
                  linebreak()
                  text(size: 7pt, weight: 500, "Last round: ")
                  text(size: 7pt, lr.at("type", default: ""))
                  if lr.at("amount", default: none) != none { text(size: 7pt, " $" + fmt-compact(lr.at("amount", default: 0))) }
                  if lr.at("date", default: none) != none { text(size: 7pt, fill: rgb(color-graphite), " (" + str(lr.at("date", default: "")) + ")") }
                }
              }

              // Target market
              let tm = comp.at("target_market", default: none)
              if tm != none {
                v(4pt)
                text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Target")
                linebreak()
                text(size: 7pt, fill: rgb(color-steel), tm.at("segment", default: "") + " / " + tm.at("focus", default: ""))
                if tm.at("company_size", default: none) != none { text(size: 7pt, fill: rgb(color-graphite), " | " + str(tm.at("company_size", default: ""))) }
              }
            },
            {
              // Right column: Strengths, Weaknesses, Strategic relevance
              let cf = comp.at("core_features", default: ())
              if cf.len() > 0 {
                text(size: 7pt, weight: 500, "Core: ")
                text(size: 7pt, fill: rgb(color-steel), cf.slice(0, calc.min(cf.len(), 4)).join(", ") + if cf.len() > 4 { "..." } else { "" })
                v(2pt)
              }
              let pf = comp.at("planned_features", default: ())
              if pf.len() > 0 {
                text(size: 7pt, weight: 500, fill: rgb(color-amber), "Planned: ")
                text(size: 7pt, fill: rgb(color-graphite), pf.slice(0, calc.min(pf.len(), 3)).join(", ") + if pf.len() > 3 { "..." } else { "" })
                v(2pt)
              }

              let strs = comp.at("strengths", default: ())
              if strs.len() > 0 {
                text(size: 8pt, weight: 600, fill: rgb(color-success), "Strengths")
                for s in strs {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-steel), sym.bullet + " " + truncate(s, 80))
                }
                v(4pt)
              }
              let weak = comp.at("weaknesses", default: ())
              if weak.len() > 0 {
                text(size: 8pt, weight: 600, fill: rgb(color-error), "Weaknesses")
                for w in weak {
                  linebreak()
                  text(size: 7pt, fill: rgb(color-steel), sym.bullet + " " + truncate(w, 80))
                }
                v(4pt)
              }
              let diff = comp.at("competitive_advantages", default: ())
              if diff.len() > 0 {
                text(size: 7pt, weight: 500, fill: rgb(color-cyan), "Advantages: ")
                text(size: 7pt, fill: rgb(color-steel), diff.slice(0, calc.min(diff.len(), 3)).join(", ") + if diff.len() > 3 { "..." } else { "" })
                v(4pt)
              }

              // Strategic relevance (truncated)
              if comp.at("strategic_relevance", default: none) != none {
                text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Strategic Relevance")
                linebreak()
                text(size: 7pt, fill: rgb(color-steel), truncate(comp.at("strategic_relevance", default: ""), 200))
                v(4pt)
              }

              // Integration (truncated)
              if comp.at("integration_opportunity", default: none) != none {
                text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Integration")
                linebreak()
                text(size: 7pt, fill: rgb(color-steel), truncate(comp.at("integration_opportunity", default: ""), 150))
              }
            },
          )

          // Compact traction + technology + pricing row (if present)
          let tr = comp.at("traction", default: none)
          let tech = comp.at("technology", default: none)
          let pr = comp.at("pricing", default: none)
          if tr != none or tech != none or pr != none or comp.at("github", default: none) != none or comp.at("team_notes", default: none) != none {
            v(3pt)
            // Traction metrics — compact single line
            if tr != none {
              let tr-parts = ()
              if tr.at("arr", default: none) != none { tr-parts.push("ARR: $" + fmt-compact(tr.at("arr", default: 0))) }
              if tr.at("arr_date", default: none) != none { tr-parts.push("(" + str(tr.at("arr_date", default: "")) + ")") }
              if tr.at("arr_growth", default: none) != none { tr-parts.push("Growth: " + str(tr.at("arr_growth", default: ""))) }
              if tr.at("github_stars", default: none) != none { tr-parts.push("Stars: " + fmt-number(tr.at("github_stars", default: 0))) }
              if tr.at("github_forks", default: none) != none { tr-parts.push("Forks: " + fmt-number(tr.at("github_forks", default: 0))) }
              if tr.at("stars_timeframe", default: none) != none { tr-parts.push("(" + str(tr.at("stars_timeframe", default: "")) + ")") }
              if tr.at("website_monthly_visits", default: none) != none { tr-parts.push("Web: " + fmt-compact(tr.at("website_monthly_visits", default: 0)) + "/mo") }
              if tr.at("website_visits_date", default: none) != none { tr-parts.push("(" + str(tr.at("website_visits_date", default: "")) + ")") }
              if tr.at("website_traffic_source", default: none) != none { tr-parts.push("[" + str(tr.at("website_traffic_source", default: "")) + "]") }
              if tr.at("npm_version", default: none) != none { tr-parts.push("npm: " + str(tr.at("npm_version", default: ""))) }
              if tr.at("largest_customer_mrr", default: none) != none { tr-parts.push("Top MRR: $" + fmt-compact(tr.at("largest_customer_mrr", default: 0))) }
              if tr.at("companies_on_platform", default: none) != none { tr-parts.push("Companies: " + fmt-number(tr.at("companies_on_platform", default: 0))) }
              if tr.at("cash_flows_through_platform", default: none) != none { tr-parts.push("Cash flow: $" + fmt-compact(tr.at("cash_flows_through_platform", default: 0))) }
              if tr.at("active_ad_campaigns", default: none) != none { tr-parts.push("Ads: " + str(tr.at("active_ad_campaigns", default: 0))) }
              if tr.at("combined_ad_spend_daily", default: none) != none { tr-parts.push("Ad spend: $" + str(tr.at("combined_ad_spend_daily", default: 0)) + "/day") }
              if tr.at("discord", default: none) != none { tr-parts.push("Discord: " + to-str(tr.at("discord", default: false))) }
              if tr-parts.len() > 0 {
                text(size: 7pt, weight: 600, fill: rgb(color-graphite), "Traction: ")
                text(size: 6pt, fill: rgb(color-steel), tr-parts.join(" | "))
                linebreak()
              }
            }
            // Pricing — compact single line
            if pr != none {
              let pr-parts = ()
              if pr.at("model", default: none) != none { pr-parts.push(str(pr.at("model", default: ""))) }
              if pr.at("revenue_share", default: none) != none { pr-parts.push("Rev share: " + str(int(float(pr.at("revenue_share", default: 0)) * 100)) + "%") }
              if pr.at("revenue_share_notes", default: none) != none { pr-parts.push(str(pr.at("revenue_share_notes", default: ""))) }
              if pr.at("includes", default: none) != none { pr-parts.push("Incl: " + truncate(pr.at("includes", default: ""), 40)) }
              let tiers = pr.at("tiers", default: ())
              if tiers.len() > 0 {
                for t in tiers {
                  let tp = t.at("name", default: "")
                  if t.at("price", default: none) != none { tp = tp + " " + fmt-currency(t.at("price", default: 0), currency: t.at("currency", default: entity-currency)) }
                  if t.at("period", default: none) != none { tp = tp + "/" + str(t.at("period", default: "")) }
                  pr-parts.push(tp)
                }
              }
              let pt = pr.at("planned_tier", default: none)
              if pt != none {
                let ptp = "Planned: " + pt.at("name", default: "")
                if pt.at("price", default: none) != none { ptp = ptp + " " + fmt-currency(pt.at("price", default: 0)) }
                pr-parts.push(ptp)
              }
              if pr-parts.len() > 0 {
                text(size: 7pt, weight: 600, fill: rgb(color-graphite), "Pricing: ")
                text(size: 6pt, fill: rgb(color-steel), pr-parts.join(" | "))
                linebreak()
              }
            }
            // Technology + misc — compact
            if tech != none and type(tech) == dictionary {
              text(size: 7pt, weight: 600, fill: rgb(color-graphite), "Tech: ")
              text(size: 6pt, fill: rgb(color-steel), tech.pairs().map(((k, v)) => k + ": " + str(v)).join(" | "))
              linebreak()
            }
            if comp.at("github", default: none) != none {
              text(size: 6pt, fill: rgb(color-graphite), "GitHub: " + str(comp.at("github", default: "")))
              if comp.at("team_notes", default: none) != none {
                text(size: 6pt, fill: rgb(color-graphite), " | " + truncate(comp.at("team_notes", default: ""), 60))
              }
            } else if comp.at("team_notes", default: none) != none {
              text(size: 6pt, fill: rgb(color-graphite), truncate(comp.at("team_notes", default: ""), 80))
            }
          }

          // Sources (very compact)
          let src = comp.at("sources", default: ())
          if src.len() > 0 {
            v(2pt)
            text(size: 6pt, fill: rgb(color-silver), "Sources: " + src.join(", "))
          }
        }
      )
    }
  }
}

// Legal section — contracts, security controls, policies, action items
#import "../theme.typ": *

#let render-legal() = {
  let legal = data.at("legal", default: (:))
  let contracts = legal.at("contracts", default: ())
  let controls = legal.at("controls", default: ())
  let policies = legal.at("policies", default: ())
  let action-items = legal.at("action_items", default: ())

  if contracts.len() == 0 and controls.len() == 0 and policies.len() == 0 and action-items.len() == 0 { return }

  section-heading("Legal & Compliance")

  // --- Contracts ---
  if contracts.len() > 0 {
    subsection-heading("Contracts")

    table(
      columns: (1fr, auto, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "TITLE"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "COUNTERPARTY"),
        text(weight: 600, size: 8pt, "EFFECTIVE"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for c in contracts {
        (
          text(size: 9pt, c.at("title", default: "")),
          text(size: 9pt, c.at("type", default: "")),
          text(size: 8pt, font: font-mono, c.at("counterparty", default: "")),
          text(size: 9pt, c.at("effective_date", default: "")),
          status-badge(c.at("status", default: "")),
        )
      }
    )

    // Detailed contract cards
    for c in contracts {
      anchor(c.at("id", default: ""))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          grid(
            columns: (1fr, auto),
            text(size: 10pt, weight: 600, c.at("title", default: "")),
            status-badge(c.at("status", default: "")),
          )
          v(4pt)

          // Entity — linked
          if c.at("entity", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), "Entity: ")
            pathref(str(c.at("entity", default: "")))
            h(12pt)
          }

          // Value
          let val = c.at("value", default: none)
          if val != none {
            text(size: 9pt, weight: 500,
              fmt-currency(val.at("amount", default: 0), currency: val.at("currency", default: entity-currency))
              + " (" + val.at("frequency", default: "") + ")")
            v(2pt)
          }

          // Dates
          let parts = ()
          parts.push("Effective: " + c.at("effective_date", default: ""))
          if c.at("expiration_date", default: none) != none { parts.push("Expires: " + str(c.at("expiration_date", default: ""))) }
          if c.at("auto_renewal", default: none) != none { parts.push("Auto-renew: " + to-str(c.at("auto_renewal", default: false))) }
          if c.at("renewal_term_months", default: none) != none { parts.push("Renewal: " + str(c.at("renewal_term_months", default: 0)) + " months") }
          if c.at("notice_period_days", default: none) != none { parts.push("Notice: " + str(c.at("notice_period_days", default: 0)) + " days") }
          text(size: 8pt, fill: rgb(color-graphite), parts.join(" | "))

          if c.at("governing_law", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Governing law: " + str(c.at("governing_law", default: "")))
          }
          if c.at("dispute_resolution", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), " | Dispute: " + str(c.at("dispute_resolution", default: "")))
          }

          // Counterparty — linked if it's a pathref
          if c.at("counterparty", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Counterparty: ")
            pathref(str(c.at("counterparty", default: "")))
          }

          // Contract subtype
          if c.at("contract_subtype", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Subtype: " + str(c.at("contract_subtype", default: "")))
          }

          // Employment-specific fields
          if c.at("probation_months", default: none) != none or c.at("leave_days_per_year", default: none) != none or c.at("working_hours_per_week", default: none) != none or c.at("social_insurance_status", default: none) != none {
            v(4pt)
            let emp-parts = ()
            if c.at("probation_months", default: none) != none { emp-parts.push("Probation: " + str(c.at("probation_months", default: "")) + " months") }
            if c.at("leave_days_per_year", default: none) != none { emp-parts.push("Leave: " + str(c.at("leave_days_per_year", default: "")) + " days/year") }
            if c.at("working_hours_per_week", default: none) != none { emp-parts.push("Hours: " + str(c.at("working_hours_per_week", default: "")) + "/week") }
            if c.at("social_insurance_status", default: none) != none { emp-parts.push("Social insurance: " + str(c.at("social_insurance_status", default: ""))) }
            text(size: 8pt, fill: rgb(color-graphite), emp-parts.join(" | "))
          }

          // Compensation
          let comp = c.at("compensation", default: none)
          if comp != none {
            v(4pt)
            text(size: 8pt, weight: 600, fill: rgb(color-graphite), "Compensation")

            let base = comp.at("base_salary", default: none)
            if base != none {
              linebreak()
              text(size: 9pt, weight: 500, "Base: ")
              text(size: 9pt,
                fmt-currency(base.at("amount", default: 0), currency: base.at("currency", default: entity-currency))
                + " (" + base.at("frequency", default: "") + ")")
            }

            let variable = comp.at("variable", default: none)
            if variable != none {
              linebreak()
              text(size: 9pt, weight: 500, "Variable: ")
              text(size: 9pt, variable.at("type", default: ""))
              if variable.at("percentage", default: none) != none {
                text(size: 9pt, " " + str(variable.at("percentage", default: 0)) + "%")
              }
              if variable.at("cap_percentage", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " (cap: " + str(variable.at("cap_percentage", default: 0)) + "%)")
              }
              if variable.at("description", default: none) != none {
                linebreak()
                text(size: 8pt, fill: rgb(color-steel), str(variable.at("description", default: "")))
              }
            }

            let benefits = comp.at("benefits", default: ())
            if benefits.len() > 0 {
              v(2pt)
              text(size: 8pt, weight: 500, "Benefits:")
              for b in benefits {
                linebreak()
                text(size: 8pt, sym.bullet + " " + b.at("type", default: ""))
                if b.at("description", default: none) != none {
                  text(size: 8pt, fill: rgb(color-graphite), " — " + str(b.at("description", default: "")))
                }
                let b-parts = ()
                if b.at("value", default: none) != none { b-parts.push("Value: " + str(b.at("value", default: ""))) }
                if b.at("legal_basis", default: none) != none { b-parts.push("Basis: " + str(b.at("legal_basis", default: ""))) }
                if b.at("tax_treatment", default: none) != none { b-parts.push("Tax: " + str(b.at("tax_treatment", default: ""))) }
                if b-parts.len() > 0 {
                  text(size: 7pt, fill: rgb(color-graphite), " (" + b-parts.join(", ") + ")")
                }
              }
            }
          }

          // Key terms
          let terms = c.at("key_terms", default: ())
          if terms.len() > 0 {
            v(4pt)
            for t in terms {
              text(size: 8pt, sym.bullet + " " + str(t))
              linebreak()
            }
          }

          // Amendments
          let amend = c.at("amendments", default: ())
          if amend.len() > 0 {
            v(4pt)
            text(size: 8pt, weight: 500, "Amendments:")
            for a in amend {
              linebreak()
              text(size: 8pt, a.at("date", default: "") + ": " + a.at("description", default: ""))
              if a.at("value_change", default: none) != none {
                text(size: 8pt, fill: rgb(color-graphite), " (" + str(a.at("value_change", default: 0)) + ")")
              }
            }
          }

          // Documents
          let docs = c.at("documents", default: ())
          if docs.len() > 0 {
            v(4pt)
            text(size: 8pt, weight: 500, "Documents:")
            for d in docs {
              linebreak()
              text(size: 8pt, font: font-mono, d.at("path", default: ""))
              if d.at("hash", default: none) != none {
                text(size: 7pt, fill: rgb(color-graphite), " [" + str(d.at("hash", default: "")) + "]")
              }
            }
          }

          // Related decisions — linked
          let rel = c.at("related_decisions", default: ())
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

  // --- Security Controls ---
  if controls.len() > 0 {
    v(12pt)
    subsection-heading("Security Controls")

    for ctrl in controls {
      anchor(ctrl.at("id", default: ctrl.at("control_id", default: "")))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          grid(
            columns: (auto, 1fr, auto),
            column-gutter: 8pt,
            text(size: 9pt, font: font-mono, weight: 600, ctrl.at("control_id", default: "")),
            text(size: 10pt, weight: 500, ctrl.at("title", default: "")),
            status-badge(ctrl.at("status", default: "")),
          )
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Catalog: " + ctrl.at("catalog", default: ""))

          // Implementation
          let impl = ctrl.at("implementation", default: none)
          if impl != none {
            v(4pt)
            text(size: 9pt, impl.at("description", default: ""))
            let comps = impl.at("components", default: ())
            if comps.len() > 0 {
              v(2pt)
              for comp in comps {
                text(size: 8pt, sym.bullet + " " + comp.at("name", default: "") + " (" + comp.at("type", default: "") + ") -- " + comp.at("role", default: ""))
                linebreak()
              }
            }
          }

          // Evidence
          let evidence = ctrl.at("evidence", default: ())
          if evidence.len() > 0 {
            v(4pt)
            text(size: 8pt, weight: 500, "Evidence:")
            for e in evidence {
              linebreak()
              text(size: 8pt, e.at("type", default: "") + ": ")
              text(size: 8pt, font: font-mono, e.at("path", default: ""))
            }
          }

          // Assessment
          if ctrl.at("last_assessed", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Last assessed: " + str(ctrl.at("last_assessed", default: "")))
            if ctrl.at("assessor", default: none) != none {
              text(size: 8pt, fill: rgb(color-graphite), " by ")
              pathref(str(ctrl.at("assessor", default: "")))
            }
          }

          // Compliance mappings
          let soc2 = ctrl.at("soc2_mapping", default: ())
          if soc2.len() > 0 {
            v(4pt)
            text(size: 8pt, weight: 500, "SOC 2: ")
            text(size: 8pt, soc2.map(s => s.at("criteria", default: "")).join(", "))
          }

          let iso = ctrl.at("iso27001_mapping", default: ())
          if iso.len() > 0 {
            v(2pt)
            text(size: 8pt, weight: 500, "ISO 27001: ")
            text(size: 8pt, iso.map(m => m.at("control", default: "")).join(", "))
          }

          let gdpr = ctrl.at("gdpr_mapping", default: ())
          if gdpr.len() > 0 {
            v(2pt)
            text(size: 8pt, weight: 500, "GDPR: ")
            text(size: 8pt, gdpr.map(m => m.at("article", default: "")).join(", "))
          }

          let nist = ctrl.at("nist_csf_mapping", default: ())
          if nist.len() > 0 {
            v(2pt)
            text(size: 8pt, weight: 500, "NIST CSF: ")
            text(size: 8pt, nist.map(m => m.at("subcategory", default: "")).join(", "))
          }

          let cis = ctrl.at("cis_mapping", default: ())
          if cis.len() > 0 {
            v(2pt)
            text(size: 8pt, weight: 500, "CIS: ")
            text(size: 8pt, cis.map(m => m.at("safeguard", default: "")).join(", "))
          }

          // Related decisions — linked
          let rel = ctrl.at("related_decisions", default: ())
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

  // --- Policies ---
  if policies.len() > 0 {
    v(12pt)
    subsection-heading("Policies")

    for pol in policies {
      anchor(pol.at("id", default: ""))
      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          grid(
            columns: (1fr, auto),
            text(size: 10pt, weight: 600, pol.at("name", default: "")),
            status-badge(pol.at("status", default: "")),
          )
          if pol.at("description", default: none) != none {
            v(2pt)
            text(size: 9pt, str(pol.at("description", default: "")))
          }
          if pol.at("scope", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Scope: " + str(pol.at("scope", default: "")))
          }
          let date-parts = ()
          if pol.at("effective_date", default: none) != none { date-parts.push("Effective: " + str(pol.at("effective_date", default: ""))) }
          if pol.at("review_date", default: none) != none { date-parts.push("Review: " + str(pol.at("review_date", default: ""))) }
          if date-parts.len() > 0 {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), date-parts.join(" | "))
          }
          if pol.at("owner", default: none) != none {
            v(2pt)
            text(size: 8pt, fill: rgb(color-graphite), "Owner: ")
            pathref(str(pol.at("owner", default: "")))
          }
          let provisions = pol.at("provisions", default: ())
          if provisions.len() > 0 {
            v(4pt)
            for p in provisions {
              text(size: 8pt, sym.bullet + " " + str(p))
              linebreak()
            }
          }
          let rel = pol.at("related_decisions", default: ())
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

  // --- Action Items ---
  if action-items.len() > 0 {
    // Render action items on a landscape page for better fit
    page(flipped: true, margin: (top: 72pt, bottom: 64pt, left: 56pt, right: 56pt))[
      #subsection-heading("Legal Action Items")

      #table(
        columns: (1fr, auto, auto, auto),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "ITEM"),
          text(weight: 600, size: 8pt, "PRIORITY"),
          text(weight: 600, size: 8pt, "DUE DATE"),
          text(weight: 600, size: 8pt, "STATUS"),
        ),
        ..for ai in action-items {
          (
            {
              text(size: 9pt, ai.at("item", default: ""))
              if ai.at("note", default: none) != none {
                linebreak()
                text(size: 8pt, fill: rgb(color-graphite), str(ai.at("note", default: "")))
              }
            },
            text(size: 8pt, ai.at("priority", default: "")),
            text(size: 8pt, ai.at("due_date", default: "")),
            status-badge(ai.at("status", default: "")),
          )
        }
      )
    ]
  }
}

// ==========================================================================
// B2C extension
//
// Privacy classification: COPPA / GDPR-K / age-gate / store content ratings /
// AdMob category filter. Structured replacement for prose-stashed classification
// content that previously lived on `Policy.provisions` strings.
// ==========================================================================

#let render-privacy-classification(data) = {
  let cls = data.at("privacy_classification", default: none)
  if cls == none { return }

  v(10pt)
  text(size: 9pt, weight: 600, fill: rgb(color-ink), "Privacy classification")
  linebreak()
  if cls.at("product", default: none) != none {
    text(size: 7.5pt, fill: rgb(color-graphite),
      "Product: " + str(cls.at("product", default: "")))
    linebreak()
  }
  text(size: 7.5pt, fill: rgb(color-graphite),
    (if cls.at("coppa", default: false) { "COPPA applies" } else { "COPPA does not apply" })
    + " · "
    + (if cls.at("gdpr_kids", default: false) { "GDPR-K applies" } else { "GDPR-K does not apply" })
  )
  let gmin = cls.at("gdpr_k_minimum_age", default: none)
  if gmin != none {
    text(size: 7pt, fill: rgb(color-graphite),
      " (GDPR-K min age " + str(gmin) + ")")
  }
  linebreak()
  let age-gate = cls.at("age_gate", default: none)
  if age-gate != none {
    text(size: 7.5pt, weight: 500, "Age gate")
    linebreak()
    text(size: 7pt, fill: rgb(color-graphite),
      "Minimum age: " + str(age-gate.at("minimum_age", default: "")))
    linebreak()
    let verif = age-gate.at("verification", default: (:))
    let kind = verif.at("kind", default: "")
    text(size: 7pt, fill: rgb(color-graphite), "Verification: " + str(kind))
    if verif.at("provider", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite), " · provider=" + str(verif.at("provider", default: "")))
    }
    if verif.at("flow", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite), " · flow=" + str(verif.at("flow", default: "")))
    }
    linebreak()
    let surfaces = age-gate.at("gated_surfaces", default: ())
    if surfaces.len() > 0 {
      text(size: 7pt, fill: rgb(color-graphite), "Gated surfaces: " + surfaces.join(", "))
      linebreak()
    }
    if age-gate.at("failure_behaviour", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite),
        "On failure: " + str(age-gate.at("failure_behaviour", default: "")))
      linebreak()
    }
  }
  if cls.at("app_store_content_rating", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "App Store content rating: " + str(cls.at("app_store_content_rating", default: "")))
    linebreak()
  }
  if cls.at("admob_category_filter", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "AdMob category filter: " + str(cls.at("admob_category_filter", default: "")))
    linebreak()
  }
  if cls.at("policy", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "Policy: " + str(cls.at("policy", default: "")))
    linebreak()
  }
  if cls.at("notes", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), str(cls.at("notes", default: "")))
    linebreak()
  }
}

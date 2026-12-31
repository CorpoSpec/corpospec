// Product section
#import "../theme.typ": *
#import "@preview/fletcher:0.5.8": diagram, node, edge

#let render-product() = {
  let products = data.at("products", default: ())
  if products.len() == 0 { return }

  section-heading("Product")

  for product in products {
    anchor(product.at("id", default: ""))

    // Product header
    text(size: 14pt, weight: 600, product.at("name", default: ""))
    if product.at("stage", default: none) != none {
      h(8pt)
      status-badge(product.at("stage", default: ""))
    }
    v(4pt)

    // Tagline
    if product.at("tagline", default: none) != none {
      block(
        width: 100%,
        inset: (x: 12pt, y: 8pt),
        radius: 4pt,
        fill: rgb(color-ghost),
        stroke: (left: 3pt + rgb(color-cyan)),
        text(size: 11pt, style: "italic", product.at("tagline", default: "")),
      )
      v(6pt)
    }

    // Description
    if product.at("description", default: none) != none {
      text(size: 10pt, str(product.at("description", default: "")).replace("\n", " ").trim())
      v(8pt)
    }

    // URL
    if product.at("url", default: none) != none {
      text(size: 9pt, fill: rgb(color-graphite), "URL: ")
      text(size: 9pt, fill: rgb(color-cyan), product.at("url", default: ""))
      v(8pt)
    }

    // Target customers (typed field)
    let target-customers = product.at("target_customers", default: ())
    if target-customers.len() > 0 {
      text(size: 10pt, weight: 600, "Target Customers")
      v(4pt)
      for tc in target-customers {
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), tc.at("priority", default: "") + ": ")
        text(size: 9pt, tc.at("segment", default: ""))
        if tc.at("description", default: none) != none {
          text(size: 9pt, " — " + str(tc.at("description", default: "")))
        }
        if tc.at("icp_reference", default: none) != none {
          text(size: 9pt, " (")
          pathref(str(tc.at("icp_reference", default: "")))
          text(size: 9pt, ")")
        }
        linebreak()
      }
      v(4pt)
    }

    // Value proposition (typed field)
    let vp-typed = product.at("value_proposition", default: none)
    if vp-typed != none {
      text(size: 10pt, weight: 600, "Value Proposition")
      v(4pt)
      if vp-typed.at("primary_pain", default: none) != none {
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Primary Pain: ")
        text(size: 9pt, str(vp-typed.at("primary_pain", default: "")))
        linebreak()
      }
      if vp-typed.at("solution", default: none) != none {
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Solution: ")
        text(size: 9pt, str(vp-typed.at("solution", default: "")))
        linebreak()
      }
      if vp-typed.at("measurement_gap", default: none) != none {
        text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Measurement Gap: ")
        text(size: 9pt, str(vp-typed.at("measurement_gap", default: "")))
        linebreak()
      }
      v(4pt)
    }

    // Design principles (typed field)
    let design-principles = product.at("design_principles", default: ())
    if design-principles.len() > 0 {
      text(size: 10pt, weight: 600, "Design Principles")
      v(4pt)
      for dp in design-principles {
        text(size: 9pt, weight: 600, dp.at("name", default: ""))
        text(size: 9pt, " — " + dp.at("description", default: ""))
        if dp.at("anti_pattern", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Anti-pattern: " + str(dp.at("anti_pattern", default: "")))
        }
        linebreak()
      }
      v(4pt)
    }

    // Custom metadata (target customer, value proposition, etc.)
    let custom = product.at("custom", default: none)
    if custom != none {
      // Target customer
      let tc = custom.at("target_customer", default: none)
      if tc != none {
        if tc.at("co_primary_1", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Primary Customer 1: ")
          text(size: 9pt, str(tc.at("co_primary_1", default: "")))
          v(4pt)
        }
        if tc.at("co_primary_2", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Primary Customer 2: ")
          text(size: 9pt, str(tc.at("co_primary_2", default: "")))
          v(4pt)
        }
        if tc.at("primary", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Primary Customer: ")
          text(size: 9pt, str(tc.at("primary", default: "")))
          v(4pt)
        }
        if tc.at("secondary", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Secondary Customer: ")
          text(size: 9pt, str(tc.at("secondary", default: "")))
          v(4pt)
        }
        let icp-refs = tc.at("icp_references", default: ())
        if icp-refs.len() > 0 {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "ICP References: ")
          for (j, ref) in icp-refs.enumerate() {
            if j > 0 { text(size: 9pt, ", ") }
            pathref(str(ref))
          }
          v(2pt)
        }
        if tc.at("icp_reference", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Primary ICP: ")
          pathref(str(tc.at("icp_reference", default: "")))
          v(2pt)
        }
        if tc.at("secondary_icp_reference", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Secondary ICP: ")
          pathref(str(tc.at("secondary_icp_reference", default: "")))
          v(2pt)
        }
      }

      // Value proposition
      let vp = custom.at("value_proposition", default: none)
      if vp != none {
        v(4pt)
        if vp.at("primary_pain_founders", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Pain (Founders): ")
          text(size: 9pt, str(vp.at("primary_pain_founders", default: "")))
          v(2pt)
        }
        if vp.at("primary_pain_leadership", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Pain (Leadership): ")
          text(size: 9pt, str(vp.at("primary_pain_leadership", default: "")))
          v(2pt)
        }
        if vp.at("primary_pain", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Primary Pain: ")
          text(size: 9pt, str(vp.at("primary_pain", default: "")))
          v(2pt)
        }
        if vp.at("solution", default: none) != none {
          text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Solution: ")
          text(size: 9pt, str(vp.at("solution", default: "")))
          v(4pt)
        }
      }

      // Stage value shift
      let shift = custom.at("stage_value_shift", default: none)
      if shift != none {
        v(4pt)
        text(size: 9pt, weight: 600, "Stage Value Shift")
        v(2pt)
        for (key, val) in shift.pairs() {
          text(size: 8pt, weight: 500, fill: rgb(color-graphite), str(key) + ": ")
          text(size: 9pt, str(val))
          linebreak()
        }
        v(4pt)
      }

      // --- Marketecture Diagram ---
      let mkt = custom.at("marketecture", default: none)
      if mkt != none {
        v(8pt)
        subsection-heading(mkt.at("title", default: "Platform Architecture"))
        v(4pt)

        let stk = mkt.at("stakeholders", default: ())
        let cap = mkt.at("capabilities", default: ())
        let fnd = mkt.at("foundations", default: ())

        if stk.len() >= 3 and cap.len() >= 3 and fnd.len() >= 3 {
          // A4 usable width: 595pt - 56pt left - 56pt right = 483pt
          // 3 columns + spacing must fit; constrain each node width
          let node-w = 140pt
          let mkt-node(pos, title, desc, bg) = node(pos,
            box(width: node-w - 16pt, align(center)[
              #text(size: 8pt, weight: 600, title)\
              #text(size: 7pt, fill: rgb(color-graphite), desc)
            ]),
            fill: bg, inset: 8pt, corner-radius: 4pt, width: node-w)

          align(center, diagram(
            spacing: (12pt, 20pt),
            node-stroke: 0.5pt + rgb(color-mist),
            edge-stroke: 1pt + rgb(color-silver),

            // Row labels (placed above each row, spanning full width)
            node((-0.6, 0), text(size: 7pt, weight: 600, fill: rgb(color-graphite), "STAKEHOLDERS"),
              stroke: none, fill: none),
            node((-0.6, 1), text(size: 7pt, weight: 600, fill: rgb(color-graphite), "CAPABILITIES"),
              stroke: none, fill: none),
            node((-0.6, 2), text(size: 7pt, weight: 600, fill: rgb(color-graphite), "FOUNDATIONS"),
              stroke: none, fill: none),

            // Stakeholders (row 0)
            mkt-node((0, 0), stk.at(0).at("name"), stk.at(0).at("description", default: ""), rgb(color-ghost)),
            mkt-node((1, 0), stk.at(1).at("name"), stk.at(1).at("description", default: ""), rgb(color-ghost)),
            mkt-node((2, 0), stk.at(2).at("name"), stk.at(2).at("description", default: ""), rgb(color-ghost)),

            // Capabilities (row 1)
            mkt-node((0, 1), cap.at(0).at("name"), cap.at(0).at("description", default: ""), rgb(color-cyan).lighten(92%)),
            mkt-node((1, 1), cap.at(1).at("name"), cap.at(1).at("description", default: ""), rgb(color-cyan).lighten(92%)),
            mkt-node((2, 1), cap.at(2).at("name"), cap.at(2).at("description", default: ""), rgb(color-cyan).lighten(92%)),

            // Foundations (row 2)
            mkt-node((0, 2), fnd.at(0).at("name"), fnd.at(0).at("description", default: ""), rgb(color-amber).lighten(90%)),
            mkt-node((1, 2), fnd.at(1).at("name"), fnd.at(1).at("description", default: ""), rgb(color-amber).lighten(90%)),
            mkt-node((2, 2), fnd.at(2).at("name"), fnd.at(2).at("description", default: ""), rgb(color-amber).lighten(90%)),

            // Edges: stakeholders → capabilities
            edge((0, 0), (0, 1), "->", stroke: 1pt + rgb(color-cyan)),
            edge((1, 0), (1, 1), "->", stroke: 1pt + rgb(color-cyan)),
            edge((2, 0), (2, 1), "->", stroke: 1pt + rgb(color-cyan)),

            // Edges: capabilities → foundations
            edge((0, 1), (0, 2), "->", stroke: 1pt + rgb(color-amber)),
            edge((1, 1), (1, 2), "->", stroke: 1pt + rgb(color-amber)),
            edge((2, 1), (2, 2), "->", stroke: 1pt + rgb(color-amber)),

            // Cross-connections (capabilities interact)
            edge((0, 1), (1, 1), "<->", stroke: 0.5pt + rgb(color-mist)),
            edge((1, 1), (2, 1), "<->", stroke: 0.5pt + rgb(color-mist)),
          ))
        }
      }
    }

    // Platforms
    let platforms = product.at("platforms", default: ())
    if platforms.len() > 0 {
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Platforms: ")
      for (j, p) in platforms.enumerate() {
        if j > 0 { text(size: 9pt, ", ") }
        status-badge(str(p))
      }
      v(4pt)
    }

    // Distribution
    let dist = product.at("distribution", default: ())
    if dist.len() > 0 {
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Distribution: ")
      text(size: 9pt, dist.map(str).join(", "))
      v(4pt)
    }

    // Localization
    let loc = product.at("localization", default: none)
    if loc != none {
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Localization: ")
      text(size: 9pt, str(loc.at("default_language", default: "")) + " (default)")
      let langs = loc.at("languages", default: ())
      if langs.len() > 0 {
        text(size: 9pt, " + " + str(langs.len()) + " languages")
      }
      v(4pt)
    }

    // Phases
    let phases = product.at("phases", default: ())
    if phases.len() > 0 {
      subsection-heading("Roadmap Phases")

      for phase in phases {
        let period-label = {
          let p = phase.at("period", default: none)
          if p != none {
            let s = p.at("start", default: "")
            if p.at("end", default: none) != none { s + " to " + p.at("end", default: "") } else { s }
          } else { "--" }
        }
        let deliverables = phase.at("deliverables", default: ())

        block(
          width: 100%,
          inset: 12pt,
          radius: 4pt,
          stroke: 0.5pt + rgb(color-mist),
          below: 8pt,
          breakable: true,
          {
            // Phase header row
            grid(
              columns: (1fr, auto, auto),
              column-gutter: 12pt,
              align: (left, center, right),
              text(size: 11pt, weight: 600, phase.at("name", default: "")),
              status-badge(phase.at("status", default: "")),
              text(size: 9pt, fill: rgb(color-graphite), period-label),
            )

            // Deliverables as a compact bullet list
            if deliverables.len() > 0 {
              v(4pt)
              text(size: 7.5pt, weight: 600, fill: rgb(color-graphite), "DELIVERABLES")
              v(2pt)
              // Render in a 2-column grid for compactness
              let half = calc.ceil(deliverables.len() / 2)
              let col1 = deliverables.slice(0, half)
              let col2 = deliverables.slice(half)
              set par(leading: 3.5pt)
              grid(
                columns: (1fr, 1fr),
                column-gutter: 10pt,
                {
                  for d in col1 {
                    text(size: 7.5pt, fill: rgb(color-steel), text(size: 6pt, sym.bullet) + " " + str(d))
                    linebreak()
                  }
                },
                {
                  for d in col2 {
                    text(size: 7.5pt, fill: rgb(color-steel), text(size: 6pt, sym.bullet) + " " + str(d))
                    linebreak()
                  }
                },
              )
            }
          }
        )
      }
      v(8pt)
    }

    // Technology stack
    let stack = product.at("technology_stack", default: none)
    if stack != none {
      subsection-heading("Technology Stack")

      let entries = stack.pairs()
      if entries.len() > 0 {
        table(
          columns: (120pt, 1fr),
          inset: 8pt,
          stroke: 0.5pt + rgb(color-mist),
          fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
          table.header(
            text(weight: 600, size: 8pt, "LAYER"),
            text(weight: 600, size: 8pt, "TECHNOLOGY"),
          ),
          ..for (key, value) in entries {
            (
              text(size: 9pt, weight: 500, str(key)),
              text(size: 9pt, font: font-mono, str(value)),
            )
          }
        )
      }
    }
  }

  // --- Feature Matrix ---
  let fm = data.at("feature_matrix", default: none)
  if fm != none {
    v(16pt)
    subsection-heading("Feature Matrix")

    if fm.at("name", default: none) != none {
      text(size: 10pt, weight: 600, fm.at("name", default: ""))
      v(4pt)
    }
    if fm.at("description", default: none) != none {
      text(size: 9pt, fill: rgb(color-graphite), str(fm.at("description", default: "")))
      v(8pt)
    }

    // our_features — PathRefs to product/features/*.yaml that populate the
    // "our column" of the matrix. Keeps feature inventory in ProductFeature
    // records rather than duplicating in the matrix itself.
    let ours = fm.at("our_features", default: ())
    if ours.len() > 0 {
      text(size: 8pt, weight: 600, fill: rgb(color-graphite), upper("Our features"))
      linebreak()
      for f in ours {
        text(size: 8pt, sym.bullet + " ")
        pathref(str(f))
        linebreak()
      }
      v(6pt)
    }

    let dims = fm.at("dimensions", default: ())
    if dims.len() > 0 {
      table(
        columns: (auto, 1fr),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "DIMENSION"),
          text(weight: 600, size: 8pt, "DESCRIPTION"),
        ),
        ..for dim in dims {
          (
            text(size: 9pt, weight: 500, dim.at("name", default: dim.at("id", default: ""))),
            text(size: 9pt, fill: rgb(color-graphite), str(dim.at("description", default: "--"))),
          )
        }
      )
    }
  }

  // --- Product Features ---
  let pf = data.at("product_features", default: ())
  if pf.len() > 0 {
    v(16pt)
    subsection-heading("Product Features")

    table(
      columns: (1fr, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "FEATURE"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for feat in pf {
        (
          {
            text(size: 9pt, weight: 500, feat.at("name", default: ""))
            if feat.at("description", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), str(feat.at("description", default: "")))
            }
          },
          if feat.at("status", default: none) != none {
            status-badge(feat.at("status", default: ""))
          } else {
            text(size: 8pt, fill: rgb(color-silver), "--")
          },
        )
      }
    )
  }
}

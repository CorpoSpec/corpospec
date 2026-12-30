// Brand section — foundation, colors, typography, logo, voice, architecture
#import "../theme.typ": *

#let render-brand() = {
  let brand = data.at("brand", default: (:))

  if brand.len() == 0 { return }
  section-heading("Brand")

  // --- Foundation ---
  let foundation = brand.at("foundation", default: none)
  if foundation != none {
    anchor(foundation.at("id", default: "brand-foundation"))
    subsection-heading("Brand Foundation")

    // Name
    text(size: 14pt, weight: 700, fill: rgb(color-ink), foundation.at("name", default: ""))
    v(4pt)

    // Promise — brand promise (distinct from product tagline)
    if foundation.at("promise", default: none) != none {
      block(
        width: 100%,
        inset: (x: 12pt, y: 8pt),
        radius: 4pt,
        fill: rgb(color-ghost),
        stroke: (left: 3pt + rgb(color-cyan)),
        {
          text(size: 8pt, weight: 600, fill: rgb(color-graphite), upper("Brand Promise"))
          linebreak()
          text(size: 11pt, style: "italic", foundation.at("promise", default: ""))
        },
      )
      v(8pt)
    }

    // Secondary taglines — campaign / launch / context-specific taglines
    // that run alongside the primary brand promise.
    let tags = foundation.at("secondary_taglines", default: ())
    if tags.len() > 0 {
      text(size: 8pt, weight: 600, fill: rgb(color-graphite), upper("Secondary taglines"))
      linebreak()
      for t in tags {
        text(size: 9pt, fill: rgb(color-steel), sym.bullet + " " + str(t))
        linebreak()
      }
      v(6pt)
    }

    // Purpose
    if foundation.at("purpose", default: none) != none {
      text(size: 9pt, weight: 500, fill: rgb(color-graphite), "Purpose: ")
      text(size: 10pt, foundation.at("purpose", default: ""))
      v(8pt)
    }

    // Values
    let values = foundation.at("values", default: ())
    if values.len() > 0 {
      text(size: 10pt, weight: 600, "Core Values")
      v(4pt)
      for val in values {
        block(
          width: 100%,
          inset: 8pt,
          radius: 4pt,
          stroke: 0.5pt + rgb(color-mist),
          below: 6pt,
          {
            grid(
              columns: (auto, 1fr),
              column-gutter: 8pt,
              box(
                width: 20pt, height: 20pt,
                radius: 10pt,
                fill: rgb(color-cyan),
                align(center + horizon, text(size: 10pt, weight: 700, fill: rgb(color-white), str(val.at("priority_rank", default: 0))))
              ),
              {
                text(size: 10pt, weight: 600, val.at("name", default: ""))
                linebreak()
                text(size: 9pt, fill: rgb(color-steel), val.at("description", default: ""))
                linebreak()
                text(size: 8pt, fill: rgb(color-graphite), "Behavior: " + val.at("behavioral_definition", default: ""))
                linebreak()
                text(size: 8pt, fill: rgb(color-error).lighten(20%), "Anti-pattern: " + val.at("anti_pattern", default: ""))
              },
            )
          }
        )
      }
    }

    // Personality
    let personality = foundation.at("personality", default: none)
    if personality != none {
      v(8pt)
      text(size: 10pt, weight: 600, "Brand Personality")
      v(4pt)
      text(size: 9pt, fill: rgb(color-graphite), "Archetype: ")
      text(size: 10pt, weight: 500, upper(personality.at("archetype", default: "")))
      v(4pt)

      let traits = personality.at("traits", default: ())
      if traits.len() > 0 {
        let trait-card(trait) = {
          let intensity = int(trait.at("intensity", default: 0))
          block(
            width: 100%,
            inset: 8pt,
            radius: 4pt,
            fill: rgb(color-ghost),
            stroke: 0.5pt + rgb(color-mist),
            {
              grid(
                columns: (1fr, auto),
                align: (left, right),
                text(size: 9pt, weight: 500, trait.at("name", default: "")),
                {
                  for i in range(5) {
                    box(
                      width: 10pt, height: 10pt,
                      radius: 2pt,
                      fill: if i < intensity { rgb(color-cyan) } else { rgb(color-mist) },
                    )
                    if i < 4 { h(2pt) }
                  }
                },
              )
            },
          )
        }
        // Two-column layout for traits
        let half = calc.ceil(traits.len() / 2)
        grid(
          columns: (1fr, 1fr),
          column-gutter: 8pt,
          row-gutter: 6pt,
          ..traits.map(t => trait-card(t))
        )
      }

      let axes = personality.at("spectrum_axes", default: ())
      if axes.len() > 0 {
        v(4pt)
        let axis-row(axis) = {
          let pos = int(axis.at("position", default: 5))
          block(
            width: 100%,
            inset: (x: 8pt, y: 6pt),
            radius: 4pt,
            fill: rgb(color-ghost),
            stroke: 0.5pt + rgb(color-mist),
            {
              grid(
                columns: (60pt, 1fr, 60pt),
                column-gutter: 4pt,
                align: (right, center, left),
                text(size: 8pt, fill: rgb(color-graphite), axis.at("left_pole", default: "")),
                {
                  box(width: 100%, height: 8pt, radius: 4pt, fill: rgb(color-mist),
                    box(width: pos * 10%, height: 8pt, radius: 4pt, fill: rgb(color-cyan))
                  )
                },
                text(size: 8pt, fill: rgb(color-graphite), axis.at("right_pole", default: "")),
              )
            },
          )
        }
        // Two-column layout for spectrum axes
        grid(
          columns: (1fr, 1fr),
          column-gutter: 8pt,
          row-gutter: 6pt,
          ..axes.map(a => axis-row(a))
        )
      }
    }

    // Positioning
    let pos = foundation.at("positioning", default: none)
    if pos != none {
      v(8pt)
      text(size: 10pt, weight: 600, "Positioning")
      v(4pt)
      if pos.at("frame_of_reference", default: none) != none {
        text(size: 8pt, weight: 500, fill: rgb(color-graphite), upper("Frame of Reference"))
        linebreak()
        text(size: 9pt, pos.at("frame_of_reference", default: ""))
        v(4pt)
      }
      if pos.at("point_of_difference", default: none) != none {
        text(size: 8pt, weight: 500, fill: rgb(color-graphite), upper("Point of Difference"))
        linebreak()
        text(size: 9pt, pos.at("point_of_difference", default: ""))
        v(4pt)
      }
      if pos.at("reason_to_believe", default: none) != none {
        text(size: 8pt, weight: 500, fill: rgb(color-graphite), upper("Reason to Believe"))
        linebreak()
        text(size: 9pt, pos.at("reason_to_believe", default: ""))
        v(4pt)
      }
      if pos.at("target_audience", default: none) != none {
        text(size: 8pt, weight: 500, fill: rgb(color-graphite), upper("Target Audience"))
        linebreak()
        text(size: 9pt, pos.at("target_audience", default: ""))
        v(4pt)
      }
      if pos.at("institutional_framing", default: none) != none {
        text(size: 8pt, weight: 500, fill: rgb(color-graphite), upper("Institutional Framing"))
        linebreak()
        text(size: 9pt, pos.at("institutional_framing", default: ""))
        v(4pt)
      }
    }

    // Narrative
    let narrative = foundation.at("narrative", default: none)
    if narrative != none {
      v(8pt)
      text(size: 10pt, weight: 600, "Brand Narrative")
      v(6pt)

      // Narrative arc card — accent-colored left border with label and body
      let narrative-card(label, body, accent) = {
        block(
          width: 100%,
          inset: (left: 14pt, right: 12pt, top: 10pt, bottom: 10pt),
          radius: 4pt,
          fill: rgb(color-ghost),
          stroke: (left: 3pt + rgb(accent), rest: 0.5pt + rgb(color-mist)),
          below: 2pt,
          {
            text(size: 8pt, weight: 700, fill: rgb(accent), upper(label))
            v(4pt)
            text(size: 9pt, fill: rgb(color-ink), body)
          },
        )
      }

      // Story-arc connector — a small downward chevron between cards
      let arc-connector() = {
        align(center,
          text(size: 10pt, fill: rgb(color-silver), sym.arrow.b)
        )
      }

      // Build the narrative sequence with connectors between cards
      // Each section gets a distinct accent color to convey progression
      let sections = ()
      if narrative.at("origin", default: none) != none {
        sections.push(("Origin", narrative.at("origin", default: ""), color-graphite))
      }
      if narrative.at("conflict", default: none) != none {
        sections.push(("Conflict", narrative.at("conflict", default: ""), color-amber))
      }
      if narrative.at("solution", default: none) != none {
        sections.push(("Solution", narrative.at("solution", default: ""), color-cyan))
      }
      if narrative.at("hero", default: none) != none {
        sections.push(("Hero", narrative.at("hero", default: ""), color-success))
      }
      if narrative.at("villain", default: none) != none {
        sections.push(("Villain", narrative.at("villain", default: ""), color-error))
      }
      if narrative.at("analogy", default: none) != none {
        sections.push(("Analogy", narrative.at("analogy", default: ""), color-steel))
      }

      for (i, entry) in sections.enumerate() {
        let (label, body, accent) = entry
        narrative-card(label, body, accent)
        if i < sections.len() - 1 {
          arc-connector()
        }
      }
    }

    // Related decisions — linked
    let rel = foundation.at("related_decisions", default: ())
    if rel.len() > 0 {
      v(4pt)
      text(size: 8pt, fill: rgb(color-graphite), "Related decisions: ")
      for (j, r) in rel.enumerate() {
        if j > 0 { text(size: 8pt, ", ") }
        pathref(str(r))
      }
    }
  }

  // --- Colors ---
  let colors = brand.at("colors", default: none)
  if colors != none {
    pagebreak(weak: true)
    anchor(colors.at("id", default: "brand-colors"))
    subsection-heading("Color System")

    // Render palette swatches
    let render-palette(title, palette) = {
      if palette.len() > 0 {
        text(size: 9pt, weight: 600, title)
        v(4pt)
        let display-count = calc.min(palette.len(), 6)
        grid(
          columns: range(display-count).map(_ => 1fr),
          column-gutter: 6pt,
          ..palette.slice(0, count: display-count).map(c => {
            block(width: 100%, {
              box(width: 100%, height: 32pt, radius: (top: 4pt), fill: rgb(c.at("hex", default: "#000")))
              box(
                width: 100%,
                inset: 4pt,
                radius: (bottom: 4pt),
                stroke: 0.5pt + rgb(color-mist),
                {
                  text(size: 7pt, weight: 600, c.at("name", default: ""))
                  linebreak()
                  text(size: 7pt, font: font-mono, fill: rgb(color-graphite), c.at("hex", default: ""))
                  if c.at("role", default: none) != none {
                    linebreak()
                    text(size: 6pt, fill: rgb(color-graphite), str(c.at("role", default: "")))
                  }
                  if c.at("pantone", default: none) != none {
                    linebreak()
                    text(size: 6pt, fill: rgb(color-graphite), c.at("pantone", default: ""))
                  }
                }
              )
            })
          })
        )
        v(8pt)
      }
    }

    render-palette("Primary Palette", colors.at("primary_palette", default: ()))
    render-palette("Secondary Palette", colors.at("secondary_palette", default: ()))
    render-palette("Neutral Palette", colors.at("neutral_palette", default: ()))

    // Semantic tokens
    let sem = colors.at("semantic_tokens", default: none)
    if sem != none {
      text(size: 9pt, weight: 600, "Semantic Tokens")
      v(4pt)
      let token-pairs = (("Success", sem.at("success", default: (:))), ("Warning", sem.at("warning", default: (:))), ("Error", sem.at("error", default: (:))), ("Info", sem.at("info", default: (:))))
      grid(
        columns: (1fr, 1fr, 1fr, 1fr),
        column-gutter: 6pt,
        ..for (name, token) in token-pairs {
          (block(width: 100%, {
            box(width: 100%, height: 24pt, radius: (top: 4pt), fill: rgb(token.at("default_hex", default: "#000")))
            box(width: 100%, inset: 4pt, radius: (bottom: 4pt), stroke: 0.5pt + rgb(color-mist), {
              text(size: 7pt, weight: 600, name)
              linebreak()
              text(size: 7pt, font: font-mono, fill: rgb(color-graphite), token.at("default_hex", default: ""))
              if token.at("on_color_hex", default: none) != none {
                text(size: 6pt, fill: rgb(color-graphite), " on " + token.at("on_color_hex", default: ""))
              }
              if token.at("dark_hex", default: none) != none {
                linebreak()
                text(size: 6pt, fill: rgb(color-graphite), "Dark: " + token.at("dark_hex", default: ""))
              }
              if token.at("light_hex", default: none) != none {
                linebreak()
                text(size: 6pt, fill: rgb(color-graphite), "Light: " + token.at("light_hex", default: ""))
              }
            })
          }),)
        }
      )
      v(8pt)
    }

    // Accessibility pairs
    let access = colors.at("accessibility", default: none)
    if access != none {
      text(size: 9pt, weight: 600, "Accessibility (" + access.at("standard", default: "") + ")")
      v(4pt)
      let pairs = access.at("pairs", default: ())
      if pairs.len() > 0 {
        table(
          columns: (auto, auto, auto, auto, auto),
          inset: 6pt,
          stroke: 0.5pt + rgb(color-mist),
          fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
          table.header(
            text(weight: 600, size: 7pt, "FG / BG"),
            text(weight: 600, size: 7pt, "SAMPLE"),
            text(weight: 600, size: 7pt, "RATIO"),
            text(weight: 600, size: 7pt, "AA"),
            text(weight: 600, size: 7pt, "AAA"),
          ),
          ..for pair in pairs {
            let ratio = float(pair.at("contrast_ratio", default: 0))
            // WCAG pass/fail is derived from the contrast ratio (F056 DRY) —
            // the booleans were dropped from the schema.
            let aa = ratio >= 4.5
            let aaa = ratio >= 7.0
            (
              text(size: 8pt, font: font-mono, pair.at("foreground", default: "") + " / " + pair.at("background", default: "")),
              box(width: 40pt, height: 16pt, radius: 2pt, fill: rgb(pair.at("background", default: "#FFF")),
                align(center + horizon, text(size: 8pt, weight: 600, fill: rgb(pair.at("foreground", default: "#000")), "Aa"))),
              text(size: 8pt, str(ratio) + ":1"),
              text(size: 8pt, fill: if aa { rgb(color-success) } else { rgb(color-error) },
                if aa { sym.checkmark } else { sym.times }),
              text(size: 8pt, fill: if aaa { rgb(color-success) } else { rgb(color-error) },
                if aaa { sym.checkmark } else { sym.times }),
            )
          }
        )
        // Render any documented_exception notes for pairs that intentionally
        // fail WCAG (`ContrastPair.documented_exception`).
        for pair in pairs {
          let excuse = pair.at("documented_exception", default: none)
          if excuse != none {
            text(size: 7pt, fill: rgb(color-amber),
              pair.at("foreground", default: "") + " / " + pair.at("background", default: "")
              + " — " + str(excuse))
            linebreak()
          }
        }
      }
    }

    // Dark mode config
    let dm = colors.at("dark_mode", default: none)
    if dm != none {
      v(8pt)
      text(size: 9pt, weight: 600, "Dark Mode")
      v(2pt)
      if dm.at("auto_follow_os", default: none) != none {
        text(size: 8pt, "Auto follow OS: " + to-str(dm.at("auto_follow_os", default: false)))
        h(12pt)
      }
      if dm.at("user_override", default: none) != none {
        text(size: 8pt, "User override: " + to-str(dm.at("user_override", default: false)))
        h(12pt)
      }
      if dm.at("image_treatment", default: none) != none {
        text(size: 8pt, "Image treatment: " + str(dm.at("image_treatment", default: "")))
      }
    }

    // Data viz palette
    let dviz = colors.at("data_visualization", default: ())
    if dviz.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 600, "Data Visualization")
      v(4pt)
      for palette in dviz {
        text(size: 8pt, fill: rgb(color-graphite), palette.at("palette_type", default: "") + " palette")
        if palette.at("colorblind_safe", default: none) != none and palette.at("colorblind_safe", default: false) {
          text(size: 8pt, fill: rgb(color-success), " (colorblind safe)")
        }
        v(2pt)
        let viz-c = palette.at("colors", default: ())
        for c in viz-c {
          box(width: 24pt, height: 16pt, radius: 2pt, fill: rgb(c))
          h(4pt)
        }
        v(4pt)
      }
    }

    // UI tokens
    let ui = colors.at("ui_tokens", default: ())
    if ui.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 600, "UI Color Tokens")
      v(4pt)

      for tokens in ui {
        text(size: 8pt, weight: 500, upper(tokens.at("mode", default: "") + " mode"))
        v(4pt)

        // Collect token rows — direct .at() calls for coverage detection
        let token-rows = ()
        if tokens.at("background_primary", default: none) != none { token-rows.push(("background_primary", tokens.at("background_primary"))) }
        if tokens.at("background_secondary", default: none) != none { token-rows.push(("background_secondary", tokens.at("background_secondary"))) }
        if tokens.at("surface_elevated", default: none) != none { token-rows.push(("surface_elevated", tokens.at("surface_elevated"))) }
        if tokens.at("text_primary", default: none) != none { token-rows.push(("text_primary", tokens.at("text_primary"))) }
        if tokens.at("text_secondary", default: none) != none { token-rows.push(("text_secondary", tokens.at("text_secondary"))) }
        if tokens.at("text_disabled", default: none) != none { token-rows.push(("text_disabled", tokens.at("text_disabled"))) }
        if tokens.at("border_default", default: none) != none { token-rows.push(("border_default", tokens.at("border_default"))) }
        if tokens.at("border_focused", default: none) != none { token-rows.push(("border_focused", tokens.at("border_focused"))) }
        if tokens.at("interactive_default", default: none) != none { token-rows.push(("interactive_default", tokens.at("interactive_default"))) }
        if tokens.at("interactive_hover", default: none) != none { token-rows.push(("interactive_hover", tokens.at("interactive_hover"))) }
        if tokens.at("interactive_pressed", default: none) != none { token-rows.push(("interactive_pressed", tokens.at("interactive_pressed"))) }
        if tokens.at("interactive_disabled", default: none) != none { token-rows.push(("interactive_disabled", tokens.at("interactive_disabled"))) }

        if token-rows.len() > 0 {
          table(
            columns: (auto, 1fr, auto),
            inset: 5pt,
            stroke: 0.5pt + rgb(color-mist),
            fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
            table.header(
              text(weight: 600, size: 7pt, "SWATCH"),
              text(weight: 600, size: 7pt, "TOKEN"),
              text(weight: 600, size: 7pt, "HEX"),
            ),
            ..for (field, hex) in token-rows {
              (
                box(width: 20pt, height: 14pt, radius: 2pt, fill: rgb(hex), stroke: 0.5pt + rgb(color-mist)),
                text(size: 7pt, font: font-mono, field),
                text(size: 7pt, font: font-mono, fill: rgb(color-graphite), hex),
              )
            }
          )
        }
        v(6pt)
      }
    }
  }

  // --- Typography ---
  let typo = brand.at("typography", default: none)
  if typo != none {
    pagebreak(weak: true)
    anchor(typo.at("id", default: "brand-typography"))
    subsection-heading("Typography")

    let fams = typo.at("families", default: ())
    if fams.len() > 0 {
      text(size: 9pt, weight: 600, "Type Families")
      v(4pt)
      table(
        columns: (1fr, auto, auto, auto, auto),
        inset: 8pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 8pt, "FAMILY"),
          text(weight: 600, size: 8pt, "ROLE"),
          text(weight: 600, size: 8pt, "SOURCE"),
          text(weight: 600, size: 8pt, "LICENSE"),
          text(weight: 600, size: 8pt, "VARIABLE"),
        ),
        ..for fam in fams {
          (
            {
              text(size: 9pt, weight: 500, fam.at("name", default: ""))
              if fam.at("fallback_stack", default: none) != none {
                linebreak()
                text(size: 7pt, fill: rgb(color-graphite), "Fallback: " + fam.at("fallback_stack", default: ()).join(", "))
              }
              if fam.at("file_refs", default: none) != none {
                linebreak()
                text(size: 7pt, fill: rgb(color-graphite), "Files: " + fam.at("file_refs", default: ()).join(", "))
              }
            },
            text(size: 9pt, fam.at("roles", default: ()).join(", ")),
            text(size: 9pt, fam.at("source", default: "")),
            text(size: 9pt, fam.at("license", default: "")),
            text(size: 9pt, to-str(fam.at("variable_font", default: false))),
          )
        }
      )
    }

    // Type scale
    let scale = typo.at("type_scale", default: ())
    if scale.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 600, "Type Scale")
      v(4pt)
      table(
        columns: (1fr, auto, auto, auto, auto, auto, auto),
        inset: 6pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 7pt, "TOKEN"),
          text(weight: 600, size: 7pt, "SIZE (px)"),
          text(weight: 600, size: 7pt, "SIZE (rem)"),
          text(weight: 600, size: 7pt, "WEIGHT"),
          text(weight: 600, size: 7pt, "LINE HEIGHT"),
          text(weight: 600, size: 7pt, "SPACING"),
          text(weight: 600, size: 7pt, "TRANSFORM"),
        ),
        ..for token in scale {
          (
            text(size: 8pt, font: font-mono, token.at("name", default: "")),
            text(size: 8pt, str(token.at("size_px", default: 0)) + "px"),
            text(size: 8pt, if token.at("size_rem", default: none) != none { str(token.at("size_rem", default: 0)) + "rem" } else { "--" }),
            text(size: 8pt, str(token.at("weight", default: "--"))),
            text(size: 8pt, str(token.at("line_height", default: "--"))),
            text(size: 8pt, str(token.at("letter_spacing_em", default: "--"))),
            text(size: 8pt, if token.at("transform", default: none) != none { str(token.at("transform", default: "")) } else { "--" }),
          )
        }
      )
    }

    // Weight rules
    let weights = typo.at("weight_rules", default: ())
    if weights.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 600, "Weight Rules")
      v(4pt)
      for w in weights {
        text(size: 9pt, weight: 600, str(w.at("weight_value", default: 0)) + " " + w.at("weight_name", default: ""))
        let approved = w.at("approved_contexts", default: ())
        if approved.len() > 0 {
          text(size: 8pt, fill: rgb(color-graphite), " -- " + approved.join(", "))
        }
        let prohibited = w.at("prohibited_contexts", default: ())
        if prohibited.len() > 0 {
          text(size: 8pt, fill: rgb(color-error).lighten(20%), " (not: " + prohibited.join(", ") + ")")
        }
        linebreak()
      }
    }

    // Typographic rules
    let rules = typo.at("typographic_rules", default: none)
    if rules != none {
      v(8pt)
      text(size: 9pt, weight: 600, "Typographic Rules")
      v(2pt)
      if rules.at("max_line_length_ch", default: none) != none {
        text(size: 8pt, "Max line length: " + str(rules.at("max_line_length_ch", default: 0)) + "ch")
        linebreak()
      }
      if rules.at("alignment", default: none) != none {
        text(size: 8pt, "Alignment: " + str(rules.at("alignment", default: "")))
        linebreak()
      }
      if rules.at("hyphenation", default: none) != none {
        text(size: 8pt, "Hyphenation: " + to-str(rules.at("hyphenation", default: false)))
        linebreak()
      }
      let caps = rules.at("capitalization_rules", default: ())
      if caps.len() > 0 {
        text(size: 8pt, "Capitalization: " + caps.join(", "))
      }
    }

    // Numeric typography
    let num = typo.at("numeric_typography", default: none)
    if num != none {
      v(4pt)
      if num.at("figure_style", default: none) != none {
        text(size: 8pt, "Figure style: " + str(num.at("figure_style", default: "")))
        h(12pt)
      }
      if num.at("figure_alignment", default: none) != none {
        text(size: 8pt, "Figure alignment: " + str(num.at("figure_alignment", default: "")))
      }
    }

    // Script coverage
    let scripts = typo.at("script_coverage", default: ())
    if scripts.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 600, "Script Coverage")
      v(4pt)
      table(
        columns: (auto, 1fr, 1fr, auto),
        inset: 6pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 7pt, "SCRIPT"),
          text(weight: 600, size: 7pt, "TYPEFACE"),
          text(weight: 600, size: 7pt, "FALLBACK"),
          text(weight: 600, size: 7pt, "RTL"),
        ),
        ..for sc in scripts {
          (
            text(size: 8pt, sc.at("script", default: "")),
            text(size: 8pt, sc.at("typeface", default: "")),
            text(size: 8pt, str(sc.at("fallback", default: "--"))),
            text(size: 8pt, to-str(sc.at("rtl", default: false))),
          )
        }
      )
    }
  }

  // --- Logo ---
  let logo = brand.at("logo", default: none)
  if logo != none {
    v(12pt)
    anchor(logo.at("id", default: "brand-logo"))
    subsection-heading("Logo")

    let primary = logo.at("primary", default: (:))
    text(size: 9pt, weight: 500, "Primary composition: " + primary.at("composition", default: ""))
    if primary.at("minimum_size_px", default: none) != none {
      text(size: 9pt, " | Min: " + str(primary.at("minimum_size_px", default: 0)) + "px")
    }
    if primary.at("minimum_size_mm", default: none) != none {
      text(size: 9pt, " (" + str(primary.at("minimum_size_mm", default: 0)) + "mm)")
    }
    if primary.at("file_refs", default: none) != none {
      linebreak()
      text(size: 8pt, fill: rgb(color-graphite), "Files: " + primary.at("file_refs", default: ()).join(", "))
    }
    v(4pt)

    // Variants
    let variants = logo.at("variants", default: ())
    if variants.len() > 0 {
      for v in variants {
        block(
          width: 100%, inset: 8pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 6pt,
          {
            text(size: 9pt, weight: 600, v.at("name", default: ""))
            text(size: 8pt, fill: rgb(color-graphite), " -- " + v.at("composition", default: "") + " | " + v.at("use_case", default: ""))
            let approved = v.at("contexts_approved", default: ())
            if approved.len() > 0 {
              linebreak()
              text(size: 8pt, fill: rgb(color-success), "Approved: " + approved.join(", "))
            }
            let prohibited = v.at("contexts_prohibited", default: ())
            if prohibited.len() > 0 {
              linebreak()
              text(size: 8pt, fill: rgb(color-error).lighten(20%), "Prohibited: " + prohibited.join(", "))
            }
            if v.at("file_refs", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), "Files: " + v.at("file_refs", default: ()).join(", "))
            }
          }
        )
      }
    }

    // Color expressions
    let expressions = logo.at("color_expressions", default: ())
    if expressions.len() > 0 {
      v(4pt)
      text(size: 9pt, weight: 600, "Color Expressions")
      v(2pt)
      for expr in expressions {
        text(size: 8pt, expr.at("id", default: "") + " (" + expr.at("background_type", default: "") + "): ")
        text(size: 8pt, font: font-mono, expr.at("foreground_colors", default: ()).join(", "))
        linebreak()
      }
    }

    // Clear space
    let cs = logo.at("clear_space", default: none)
    if cs != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Clear Space")
      v(2pt)
      text(size: 8pt, "Formula: " + cs.at("formula", default: ""))
      text(size: 8pt, " | Reference: " + cs.at("reference_element", default: ""))
      if cs.at("minimum_px", default: none) != none {
        text(size: 8pt, " | Min: " + str(cs.at("minimum_px", default: 0)) + "px")
      }
      if cs.at("minimum_mm", default: none) != none {
        text(size: 8pt, " (" + str(cs.at("minimum_mm", default: 0)) + "mm)")
      }
    }

    // Usage rules
    let usage = logo.at("usage_rules", default: none)
    if usage != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Usage Rules")
      v(2pt)
      let prohibited = usage.at("prohibited", default: ())
      for p in prohibited {
        text(size: 8pt, fill: rgb(color-error).lighten(20%), sym.times + " " + str(p))
        linebreak()
      }
      if usage.at("approved_background_contrast_minimum", default: none) != none {
        text(size: 8pt, "Min background contrast: " + str(usage.at("approved_background_contrast_minimum", default: 0)) + ":1")
      }
    }

    // Sizing tiers
    let tiers = logo.at("sizing_tiers", default: ())
    if tiers.len() > 0 {
      v(4pt)
      text(size: 9pt, weight: 600, "Sizing Tiers")
      v(2pt)
      for t in tiers {
        text(size: 8pt, weight: 500, t.at("name", default: ""))
        text(size: 8pt, fill: rgb(color-graphite),
          " " + str(t.at("min_px", default: "--")) + "--" + str(t.at("max_px", default: "--")) + "px"
          + " -> " + str(t.at("required_variant", default: "--")))
        linebreak()
      }
    }

    // Favicon
    let fav = logo.at("favicon", default: none)
    if fav != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Favicon")
      v(2pt)
      let sizes = fav.at("sizes", default: ())
      for s in sizes {
        text(size: 8pt, str(s.at("px", default: 0)) + "px")
        if s.at("platform", default: none) != none {
          text(size: 8pt, fill: rgb(color-graphite), " (" + s.at("platform", default: "") + ")")
        }
        if s.at("file_ref", default: none) != none {
          text(size: 7pt, fill: rgb(color-graphite), " [" + s.at("file_ref", default: "") + "]")
        }
        h(8pt)
      }
      if fav.at("background_color", default: none) != none {
        linebreak()
        text(size: 8pt, "Background: " + fav.at("background_color", default: ""))
      }
    }

    // Animation
    let anim = logo.at("animation", default: none)
    if anim != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Animation")
      v(2pt)
      if anim.at("entry_duration_ms", default: none) != none {
        text(size: 8pt, "Entry: " + str(anim.at("entry_duration_ms", default: 0)) + "ms")
        h(8pt)
      }
      if anim.at("hold_duration_ms", default: none) != none {
        text(size: 8pt, "Hold: " + str(anim.at("hold_duration_ms", default: 0)) + "ms")
        h(8pt)
      }
      if anim.at("exit_duration_ms", default: none) != none {
        text(size: 8pt, "Exit: " + str(anim.at("exit_duration_ms", default: 0)) + "ms")
        h(8pt)
      }
      if anim.at("loop_animation", default: none) != none {
        text(size: 8pt, "Loop: " + to-str(anim.at("loop_animation", default: false)))
      }
      if anim.at("file_refs", default: none) != none {
        linebreak()
        text(size: 8pt, fill: rgb(color-graphite), "Files: " + anim.at("file_refs", default: ()).join(", "))
      }
    }
  }

  // --- Voice ---
  let voice = brand.at("voice", default: none)
  if voice != none {
    pagebreak(weak: true)
    anchor(voice.at("id", default: "brand-voice"))
    subsection-heading("Voice & Tone")

    let dims = voice.at("dimensions", default: ())
    if dims.len() > 0 {
      for dim in dims {
        block(
          width: 100%, inset: 10pt, radius: 4pt, fill: rgb(color-ghost), below: 8pt,
          {
            text(size: 10pt, weight: 600, dim.at("name", default: ""))
            linebreak()
            text(size: 9pt, dim.at("definition", default: ""))
            v(4pt)
            text(size: 8pt, fill: rgb(color-success), "Sounds like: " + dim.at("sounds_like", default: ()).join(" | "))
            linebreak()
            text(size: 8pt, fill: rgb(color-error).lighten(20%), "Not: " + dim.at("does_not_sound_like", default: ()).join(" | "))
          }
        )
      }
    }

    // Tone matrix
    let tones = voice.at("tone_matrix", default: ())
    if tones.len() > 0 {
      v(4pt)
      text(size: 9pt, weight: 600, "Tone Matrix")
      v(4pt)
      for tone in tones {
        text(size: 9pt, weight: 500, tone.at("situation", default: ""))
        text(size: 8pt, fill: rgb(color-graphite), " -- " + tone.at("tone_adjustments", default: ()).join(", "))
        let examples = tone.at("examples", default: ())
        if examples.len() > 0 {
          linebreak()
          text(size: 8pt, fill: rgb(color-steel), style: "italic", "e.g. " + examples.join(" | "))
        }
        v(4pt)
      }
    }

    // Writing principles
    let wp = voice.at("writing_principles", default: none)
    if wp != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Writing Principles")
      v(2pt)
      let items = ()
      if wp.at("active_voice_required", default: none) != none { items.push("Active voice: " + to-str(wp.at("active_voice_required", default: false))) }
      if wp.at("max_sentence_words", default: none) != none { items.push("Max sentence: " + str(wp.at("max_sentence_words", default: 0)) + " words") }
      if wp.at("max_paragraph_sentences", default: none) != none { items.push("Max paragraph: " + str(wp.at("max_paragraph_sentences", default: 0)) + " sentences") }
      if wp.at("target_reading_level", default: none) != none { items.push("Reading level: " + str(wp.at("target_reading_level", default: ""))) }
      if wp.at("contractions_allowed", default: none) != none { items.push("Contractions: " + to-str(wp.at("contractions_allowed", default: false))) }
      if wp.at("humor_level", default: none) != none { items.push("Humor: " + str(wp.at("humor_level", default: ""))) }
      text(size: 8pt, items.join(" | "))
    }

    // Terminology
    let terms = voice.at("terminology", default: ())
    if terms.len() > 0 {
      v(8pt)
      text(size: 9pt, weight: 600, "Terminology")
      v(4pt)
      table(
        columns: (15%, 40%, 20%, 25%),
        inset: 6pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 7pt, "PREFERRED"),
          text(weight: 600, size: 7pt, "DEFINITION"),
          text(weight: 600, size: 7pt, "CONTEXT"),
          text(weight: 600, size: 7pt, "PROHIBITED"),
        ),
        ..for term in terms {
          (
            text(size: 8pt, weight: 600, term.at("preferred", default: "")),
            text(size: 8pt, str(term.at("definition", default: "--"))),
            text(size: 8pt, fill: rgb(color-graphite), if term.at("usage_context", default: none) != none { str(term.at("usage_context", default: "")) } else { "--" }),
            text(size: 8pt, fill: rgb(color-error).lighten(20%), term.at("prohibited", default: ()).join(", ")),
          )
        }
      )
    }

    // UI copy guidelines
    let uicg = voice.at("ui_copy_guidelines", default: none)
    if uicg != none {
      v(8pt)
      text(size: 9pt, weight: 600, "UI Copy Guidelines")
      v(2pt)
      if uicg.at("button_labels", default: none) != none {
        text(size: 8pt, weight: 500, "Button Labels: ")
        text(size: 8pt, fill: rgb(color-steel), str(uicg.at("button_labels", default: "")))
        linebreak()
      }
      if uicg.at("error_messages", default: none) != none {
        text(size: 8pt, weight: 500, "Error Messages: ")
        text(size: 8pt, fill: rgb(color-steel), str(uicg.at("error_messages", default: "")))
        linebreak()
      }
      if uicg.at("empty_states", default: none) != none {
        text(size: 8pt, weight: 500, "Empty States: ")
        text(size: 8pt, fill: rgb(color-steel), str(uicg.at("empty_states", default: "")))
        linebreak()
      }
      if uicg.at("tooltips", default: none) != none {
        text(size: 8pt, weight: 500, "Tooltips: ")
        text(size: 8pt, fill: rgb(color-steel), str(uicg.at("tooltips", default: "")))
        linebreak()
      }
    }

    // Style guide
    let sg = voice.at("style_guide", default: none)
    if sg != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Style Guide")
      v(2pt)
      if sg.at("primary_guide", default: none) != none {
        text(size: 8pt, weight: 500, "Primary Guide: ")
        text(size: 8pt, str(sg.at("primary_guide", default: "")))
        h(12pt)
      }
      if sg.at("date_format", default: none) != none {
        text(size: 8pt, weight: 500, "Date Format: ")
        text(size: 8pt, str(sg.at("date_format", default: "")))
        h(12pt)
      }
      if sg.at("number_format", default: none) != none {
        text(size: 8pt, weight: 500, "Number Format: ")
        text(size: 8pt, str(sg.at("number_format", default: "")))
        h(12pt)
      }
      if sg.at("currency_format", default: none) != none {
        text(size: 8pt, weight: 500, "Currency Format: ")
        text(size: 8pt, str(sg.at("currency_format", default: "")))
        h(12pt)
      }
    }

    // Localization
    let loc = voice.at("localization", default: none)
    if loc != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Localization")
      v(2pt)
      if loc.at("strategy", default: none) != none {
        text(size: 8pt, "Strategy: " + str(loc.at("strategy", default: "")))
        h(12pt)
      }
      if loc.at("brand_terms_handling", default: none) != none {
        text(size: 8pt, "Brand terms: " + str(loc.at("brand_terms_handling", default: "")))
        h(12pt)
      }
      let markets = loc.at("markets_with_custom_tone", default: ())
      if markets.len() > 0 {
        text(size: 8pt, "Custom tone markets: " + markets.join(", "))
      }
    }
  }

  // --- Architecture ---
  let arch = brand.at("architecture", default: none)
  if arch != none {
    v(12pt)
    anchor(arch.at("id", default: "brand-architecture"))
    subsection-heading("Brand Architecture")
    text(size: 9pt, weight: 500, "Model: " + arch.at("model", default: ""))
    text(size: 9pt, " | Master brand: " + arch.at("master_brand", default: ""))
    v(4pt)

    // Sub-brands
    let subs = arch.at("sub_brands", default: ())
    if subs.len() > 0 {
      text(size: 9pt, weight: 600, "Sub-brands")
      v(4pt)
      table(
        columns: (1fr, auto, 1fr, auto),
        inset: 6pt,
        stroke: 0.5pt + rgb(color-mist),
        fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
        table.header(
          text(weight: 600, size: 7pt, "NAME"),
          text(weight: 600, size: 7pt, "TYPE"),
          text(weight: 600, size: 7pt, "DESCRIPTION"),
          text(weight: 600, size: 7pt, "INDEPENDENCE"),
        ),
        ..for sb in subs {
          (
            {
              text(size: 8pt, weight: 500, sb.at("name", default: ""))
              if sb.at("product_ref", default: none) != none {
                linebreak()
                text(size: 7pt, fill: rgb(color-graphite), "Product: ")
                pathref(str(sb.at("product_ref", default: "")))
              }
            },
            text(size: 8pt, sb.at("relationship_type", default: "")),
            text(size: 8pt, str(sb.at("description", default: "--"))),
            text(size: 8pt, str(sb.at("visual_independence_level", default: "--")) + "/5"),
          )
        }
      )
    }

    // Naming convention
    let naming = arch.at("naming_convention", default: none)
    if naming != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Naming Convention")
      v(2pt)
      text(size: 8pt, "Pattern: " + naming.at("pattern", default: ""))
      if naming.at("max_characters", default: none) != none {
        text(size: 8pt, " (max " + str(naming.at("max_characters", default: 0)) + " chars)")
      }
      let examples = naming.at("examples", default: ())
      if examples.len() > 0 {
        linebreak()
        text(size: 8pt, fill: rgb(color-graphite), "Examples: " + examples.join(", "))
      }
      let prohibited = naming.at("prohibited_patterns", default: ())
      if prohibited.len() > 0 {
        linebreak()
        text(size: 8pt, fill: rgb(color-error).lighten(20%), "Prohibited: " + prohibited.join(", "))
      }
    }

    // Co-branding
    let co = arch.at("co_branding", default: none)
    if co != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Co-branding Rules")
      v(2pt)
      if co.at("separator_style", default: none) != none { text(size: 8pt, "Separator: " + str(co.at("separator_style", default: ""))); h(8pt) }
      if co.at("max_size_ratio", default: none) != none { text(size: 8pt, "Max ratio: " + str(co.at("max_size_ratio", default: 0))); h(8pt) }
      if co.at("min_clear_space_px", default: none) != none { text(size: 8pt, "Min space: " + str(co.at("min_clear_space_px", default: 0)) + "px") }
      let approved = co.at("approved_arrangements", default: ())
      if approved.len() > 0 {
        linebreak()
        text(size: 8pt, fill: rgb(color-graphite), "Arrangements: " + approved.join(", "))
      }
      let prohibited = co.at("prohibited_contexts", default: ())
      if prohibited.len() > 0 {
        linebreak()
        text(size: 8pt, fill: rgb(color-error).lighten(20%), "Prohibited contexts: " + prohibited.join(", "))
      }
    }

    // Governance — linked
    let gov = arch.at("governance", default: none)
    if gov != none {
      v(4pt)
      text(size: 9pt, weight: 600, "Brand Governance")
      v(2pt)
      text(size: 8pt, "Owner: ")
      pathref(str(gov.at("owner", default: "")))
      if gov.at("approval_process", default: none) != none {
        linebreak()
        text(size: 8pt, "Approval: " + str(gov.at("approval_process", default: "")))
      }
      let review = gov.at("review_required_for", default: ())
      if review.len() > 0 {
        linebreak()
        text(size: 8pt, "Review required for: " + review.join(", "))
      }
    }

    // Version history
    let versions = arch.at("version_history", default: ())
    if versions.len() > 0 {
      v(4pt)
      text(size: 9pt, weight: 600, "Version History")
      v(2pt)
      for ver in versions {
        text(size: 8pt, weight: 500, ver.at("version", default: ""))
        text(size: 8pt, fill: rgb(color-graphite), " (" + ver.at("date", default: "") + ")")
        if ver.at("approved_by", default: none) != none {
          text(size: 8pt, " by ")
          pathref(str(ver.at("approved_by", default: "")))
        }
        linebreak()
        for change in ver.at("changes", default: ()) {
          text(size: 8pt, fill: rgb(color-steel), "  " + sym.bullet + " " + str(change))
          linebreak()
        }
        if ver.at("rationale", default: none) != none {
          text(size: 7pt, fill: rgb(color-graphite), "  Rationale: " + str(ver.at("rationale", default: "")))
          linebreak()
        }
      }
    }
  }
}

// ==========================================================================
// B2C extensions
//
// Asset catalog, iconography system, and photography guidelines. Each is a
// standalone pillar file under `brand/`. Rendering is intentionally compact:
// the goal is to surface the structural presence of these extensions in the
// report PDF; deep visual treatment can follow once companies have data.
// ==========================================================================

#let render-brand-asset-catalog(data) = {
  let catalog = data.at("brand_asset_catalog", default: none)
  if catalog == none { return }
  let assets = catalog.at("assets", default: ())
  if assets.len() == 0 { return }

  v(10pt)
  text(size: 9pt, weight: 600, fill: rgb(color-ink), "Asset catalog")
  linebreak()
  text(size: 7.5pt, fill: rgb(color-graphite),
    str(assets.len()) + " asset" + (if assets.len() == 1 { "" } else { "s" })
    + " catalogued (kind, slug, role, used_in).")
  v(4pt)
  for a in assets {
    let kind = a.at("kind", default: (:))
    let kind-label = kind.at("kind", default: "other")
    text(size: 7.5pt, weight: 500, a.at("slug", default: "—"))
    text(size: 7pt, fill: rgb(color-graphite), " · " + kind-label)
    if a.at("role", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite), " · " + str(a.at("role", default: "")))
    }
    let uses = a.at("used_in", default: ())
    if uses.len() > 0 {
      text(size: 7pt, fill: rgb(color-graphite), " (used in " + str(uses.len()) + ")")
    }
    linebreak()
  }
}

#let render-brand-iconography(data) = {
  let sys = data.at("brand_iconography", default: none)
  if sys == none { return }

  v(10pt)
  text(size: 9pt, weight: 600, fill: rgb(color-ink), "Iconography system")
  linebreak()
  text(size: 7.5pt, fill: rgb(color-graphite), sys.at("name", default: ""))
  let grid = sys.at("grid", default: (:))
  let base-size = grid.at("base_size_px", default: none)
  if base-size != none {
    text(size: 7pt, fill: rgb(color-graphite),
      " — grid " + str(base-size) + "px")
    let padding = grid.at("padding_px", default: none)
    if padding != none {
      text(size: 7pt, fill: rgb(color-graphite), ", padding " + str(padding) + "px")
    }
    let shapes = grid.at("keyline_shapes", default: ())
    if shapes.len() > 0 {
      text(size: 7pt, fill: rgb(color-graphite),
        ", keylines: " + shapes.join(", "))
    }
  }
  linebreak()
  let variants = sys.at("variants", default: ())
  for v in variants {
    text(size: 7.5pt, weight: 500, v.at("slug", default: "—"))
    let style = v.at("style", default: none)
    if style != none {
      text(size: 7pt, fill: rgb(color-graphite), " · " + str(style))
    }
    let sw = v.at("stroke_width_px", default: none)
    if sw != none {
      text(size: 7pt, fill: rgb(color-graphite), " · stroke " + str(sw) + "px")
    }
    let cr = v.at("corner_radius_px", default: none)
    if cr != none {
      text(size: 7pt, fill: rgb(color-graphite), " · radius " + str(cr) + "px")
    }
    let uses = v.at("use_cases", default: ())
    if uses.len() > 0 {
      text(size: 7pt, fill: rgb(color-graphite), " · " + uses.join(", "))
    }
    linebreak()
  }
  let sources = sys.at("source_files", default: ())
  if sources.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite),
      "Source files: " + str(sources.len()))
    linebreak()
  }
  let color-usage = sys.at("color_usage", default: none)
  if color-usage != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "Colour usage: " + str(color-usage))
    linebreak()
  }
  let anti = sys.at("anti_patterns", default: ())
  for a in anti {
    text(size: 7pt, fill: rgb(color-graphite), sym.dash.em + " " + str(a))
    linebreak()
  }
}

#let render-brand-photography(data) = {
  let guide = data.at("brand_photography", default: none)
  if guide == none { return }

  v(10pt)
  text(size: 9pt, weight: 600, fill: rgb(color-ink), "Photography guidelines")
  linebreak()
  text(size: 7.5pt, fill: rgb(color-graphite), guide.at("name", default: ""))
  let style = guide.at("style", default: none)
  if style != none {
    text(size: 7pt, fill: rgb(color-graphite), " · " + str(style))
  }
  linebreak()
  let subjects = guide.at("subject_matter", default: ())
  if subjects.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite),
      "Subjects: " + subjects.join(", "))
    linebreak()
  }
  let rules = guide.at("composition_rules", default: ())
  for r in rules {
    text(size: 7pt, fill: rgb(color-graphite),
      sym.bullet + " " + str(r.at("rule", default: "")))
    linebreak()
  }
  let treat = guide.at("color_treatment", default: none)
  if treat != none {
    text(size: 7pt, fill: rgb(color-graphite), "Colour treatment: " + str(treat))
    linebreak()
  }
  let proh = guide.at("prohibited", default: ())
  if proh.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite),
      "Avoid: " + proh.join(", "))
    linebreak()
  }
  let samples = guide.at("sample_assets", default: ())
  if samples.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite),
      "Sample assets: " + str(samples.len()))
    linebreak()
  }
}

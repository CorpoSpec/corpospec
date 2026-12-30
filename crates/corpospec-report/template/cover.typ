// Cover page — dark background, company name, tagline, metadata.
#import "theme.typ": *

// Profile-to-title mapping, reused by layout.typ
#let profile-title(profile) = {
  if profile == "monthly-update" { "Monthly Investor Update" }
  else if profile == "board-pack" { "Board Pack" }
  else if profile == "data-room" { "Data Room" }
  else { "Company Briefing" }
}

#let render-cover() = {
  let entity = data.at("entities", default: ()).at(0, default: (:))
  let manifest = data.at("manifest", default: (:))
  let product = data.at("products", default: ()).at(0, default: (:))
  let foundation = data.at("brand", default: (:)).at("foundation", default: (:))
  let config = data.at("report_config", default: none)
  let profile = if config != none { config.at("profile", default: "founder-briefing") } else { "founder-briefing" }
  let period = if config != none { config.at("period", default: none) } else { none }
  let title = profile-title(profile)

  page(
    paper: "a4",
    margin: 0pt,
    header: none,
    footer: none,
    {
      // Full-page dark background
      rect(
        width: 100%,
        height: 100%,
        fill: rgb(color-ink),
        {
          // Content positioned within
          pad(x: 56pt, y: 56pt, {
            // Top: CorpoSpec version tag
            v(48pt)
            box(
              inset: (x: 10pt, y: 4pt),
              radius: 3pt,
              stroke: 0.5pt + rgb(color-steel),
              text(
                font: font-mono,
                size: 9pt,
                fill: rgb(color-graphite),
                "CorpoSpec v" + manifest.at("corpospec_version", default: "0.1.0"),
              )
            )

            v(40pt)

            // Company name
            text(
              font: font-display,
              size: 48pt,
              weight: 700,
              fill: rgb(color-white),
              upper(entity.at("trade_name", default: entity.at("legal_name", default: "Company"))),
            )

            v(12pt)

            // Report title (profile-dependent)
            text(
              font: font-body,
              size: 20pt,
              weight: 500,
              fill: rgb(color-silver),
              title,
            )

            // Period (when present in config)
            if period != none {
              v(6pt)
              text(
                font: font-mono,
                size: 14pt,
                weight: 400,
                fill: rgb(color-cyan),
                str(period),
              )
            }

            v(8pt)

            // Accent line
            line(length: 80pt, stroke: 3pt + rgb(color-cyan))

            v(24pt)

            // Tagline
            if product.at("tagline", default: none) != none {
              text(
                font: font-body,
                size: 14pt,
                weight: 400,
                fill: rgb(color-silver),
                product.at("tagline", default: ""),
              )
              v(8pt)
            }

            // Purpose
            if foundation.at("purpose", default: none) != none {
              text(
                font: font-body,
                size: 12pt,
                fill: rgb(color-silver),
                style: "italic",
                foundation.at("purpose", default: ""),
              )
            }

            v(1fr)

            // Bottom metadata grid
            grid(
              columns: (1fr, 1fr, 1fr),
              column-gutter: 16pt,
              {
                text(font: font-body, size: 8pt, fill: rgb(color-graphite), upper("Legal Entity"))
                linebreak()
                text(font: font-body, size: 11pt, fill: rgb(color-white), entity.at("legal_name", default: ""))
              },
              {
                text(font: font-body, size: 8pt, fill: rgb(color-graphite), upper("Jurisdiction"))
                linebreak()
                text(font: font-body, size: 11pt, fill: rgb(color-white),
                  entity.at("jurisdiction", default: "") + " " + entity.at("legal_form", default: ""))
              },
              {
                text(font: font-body, size: 8pt, fill: rgb(color-graphite), upper("Status"))
                linebreak()
                text(font: font-body, size: 11pt, fill: rgb(color-cyan), upper(entity.at("status", default: "")))
              },
            )

            v(16pt)

            // Generation date
            text(
              font: font-mono,
              size: 8pt,
              fill: rgb(color-steel),
              "Generated " + data.at("generated_at", default: "").slice(0, count: 10),
            )

            v(16pt)
          })
        }
      )
    }
  )
}

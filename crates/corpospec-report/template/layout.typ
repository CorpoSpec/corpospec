// Page layout, headers, and footers.
#import "theme.typ": *
#import "cover.typ": profile-title

#let company-name = {
  let entities = data.at("entities", default: ())
  if entities.len() > 0 {
    entities.first().at("trade_name", default: entities.first().at("legal_name", default: "Company"))
  } else { "Company" }
}

#let report-title = {
  let config = data.at("report_config", default: none)
  let profile = if config != none { config.at("profile", default: "founder-briefing") } else { "founder-briefing" }
  profile-title(profile)
}

#let report-layout(body) = {
  set page(
    paper: "a4",
    margin: (top: 72pt, bottom: 64pt, left: 56pt, right: 56pt),
    header: context {
      if counter(page).get().first() > 1 {
        set text(font: font-body, size: 8pt, fill: rgb(color-graphite))
        grid(
          columns: (1fr, auto),
          align: (left, right),
          text(weight: 600, upper(company-name + " — " + report-title)),
          text(data.at("report_config", default: (:)).at("period", default: data.generated_at.slice(0, count: 10))),
        )
        v(4pt)
        line(length: 100%, stroke: 0.5pt + rgb(color-mist))
      }
    },
    footer: context {
      if counter(page).get().first() > 1 {
        line(length: 100%, stroke: 0.5pt + rgb(color-mist))
        v(4pt)
        set text(font: font-body, size: 8pt, fill: rgb(color-graphite))
        grid(
          columns: (1fr, auto),
          align: (left, right),
          text("Generated from CorpoSpec v" + data.at("manifest", default: (:)).at("corpospec_version", default: "0.1.0")),
          text("Page " + str(counter(page).get().first())),
        )
      }
    },
  )

  set text(font: font-body, size: 10pt, fill: rgb(color-ink))
  set par(leading: 0.7em, spacing: 0.9em)

  // Heading styles — section-heading() and subsection-heading() emit real headings
  // that appear in the outline. These show rules control their visual appearance.
  // Keep the heading with the first block, even in a short section.
  show heading.where(level: 1): it => {
    block(width: 100%, above: 18pt, below: 10pt, sticky: true, breakable: false, {
      text(font: font-display, size: 22pt, weight: 600, fill: rgb(color-ink), it.body)
      v(4pt)
      line(length: 60pt, stroke: 2.5pt + rgb(color-cyan))
    })
  }

  show heading.where(level: 2): it => {
    v(4pt)
    block(below: 6pt, sticky: true,
      text(font: font-display, size: 14pt, weight: 600, fill: rgb(color-ink), it.body)
    )
  }

  body
}

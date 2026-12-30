// Cover page — profile, scope, recorded values and provenance.
#import "theme.typ": *
#import "statement.typ": *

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
  let config = data.at("report_config", default: (:))
  let sections = config.at("sections", default: ())
  let name = entity.at("trade_name", default: entity.at("legal_name", default: manifest.at("company_id", default: "Company")))
  let navy = rgb("#102D43")
  let sea = rgb("#78DED2")
  let subtitle = rgb("#C6D9E3")
  let fields = ()
  if "financials" in sections or "financial-highlights" in sections {
    if latest != none {
      let income = latest.at("income_statement", default: (:))
      fields = (
        ("Revenue", income.at("revenue", default: none)),
        ("Net income", income.at("net_income", default: none)),
        ("Closing cash", cash(latest)),
      ).filter(row => row.last() != none)
    }
  }

  page(
    paper: "a4", fill: navy, margin: (x: 56pt, y: 54pt),
    header: none, footer: none,
    {
      set text(font: font-body, fill: white)
      set par(spacing: 0pt)
      let meta(label, value) = {
        text(size: 9pt, weight: 600, fill: subtitle, upper(label))
        v(4pt)
        text(size: 12pt, value)
      }
      grid(columns: (1fr, auto),
        text(size: 11pt, weight: 600, "CorpoSpec"),
        text(size: 10pt, font: font-mono, fill: subtitle, "v" + manifest.corpospec_version + if "schema_version" in manifest { "  /  schema " + manifest.at("schema_version") } else { "" }),
      )
      v(8pt)
      line(length: 100%, stroke: 0.6pt + rgb("#537182"))
      v(1fr)
      text(size: 14pt, weight: 600, fill: sea, profile-title(config.at("profile", default: "")))
      v(12pt)
      text(font: font-display, size: if name.len() > 25 { 31pt } else { 43pt }, weight: 700, name)
      v(9pt)
      if "period" in config {
        text(font: font-mono, size: 15pt, fill: sea, config.period)
        v(10pt)
      }
      if "entity" in sections and "company_purpose" in entity {
        let purpose = entity.company_purpose.trim()
        if purpose.len() <= 300 {
          text(size: 13pt, fill: subtitle, purpose)
        }
      }
      v(1fr)
      if fields.len() > 0 {
        block(
          width: 100%, inset: (x: 17pt, y: 20pt), radius: 5pt,
          fill: rgb("#1C435B"),
          {
            grid(columns: (1fr, auto),
              text(size: 11pt, weight: 600, fill: sea, statement-type(latest) + "  /  " + latest.currency),
              text(size: 9pt, font: font-mono, fill: subtitle, interval(latest.period)),
            )
            v(16pt)
            grid(columns: fields.map(_ => 1fr), column-gutter: 12pt, ..fields.map(row => {
              text(size: 9pt, fill: subtitle, upper(row.first()))
              v(7pt)
              let value = fmt-currency(row.last(), currency: latest.currency)
              text(size: if value.len() > 12 { 12pt } else { 17pt }, font: font-display, weight: 600, value)
            }))
            v(15pt)
            text(size: 8pt, font: font-mono, fill: subtitle, latest.id + "  /  " + latest.entity)
          }
        )
      } else {
        let facts = ()
        if "product" in sections { facts.push(("Products", data.products.len())) }
        if "metrics" in sections or "key-metrics" in sections { facts.push(("Metric definitions", data.metrics.len())) }
        if "governance" in sections or "decisions-made" in sections { facts.push(("Decision records", data.governance.decisions.len())) }
        if facts.len() > 0 {
          line(length: 56pt, stroke: 2pt + sea)
          v(18pt)
          grid(columns: facts.map(_ => 1fr), ..facts.map(row => meta(row.first(), str(row.last()))))
        }
      }
      v(1fr)
      grid(columns: (2fr, 1fr, 1fr), column-gutter: 16pt,
        meta("Legal entity", entity.at("legal_name", default: "—")),
        meta("Jurisdiction", entity.at("jurisdiction", default: "—")),
        meta("Status", entity.at("status", default: "—")),
      )
      v(18pt)
      line(length: 100%, stroke: 0.6pt + rgb("#537182"))
      v(8pt)
      grid(columns: (1fr, auto),
        text(font: font-mono, size: 9pt, fill: subtitle, manifest.at("company_id", default: "Company") + if "created" in manifest { "  /  created " + manifest.at("created") } else { "" }),
        text(font: font-mono, size: 9pt, fill: subtitle, "Generated " + data.generated_at.slice(0, count: 10)),
      )
    }
  )
}

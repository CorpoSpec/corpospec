// Privacy & Data Protection.
//
// Surfaces GDPR processing records, DPIAs, subject requests, consents,
// DPAs, subprocessors, and retention schedules. Each subsection only
// renders when the corresponding collection is non-empty — a company
// with no DPIA records will not see a placeholder.
#import "../theme.typ": *

#let render-privacy() = {
  let privacy = data.at("privacy", default: (:))
  let processing-records = privacy.at("processing_records", default: ())
  let dpias = privacy.at("dpias", default: ())
  let subject-requests = privacy.at("subject_requests", default: ())
  let consents = privacy.at("consents", default: ())
  let dpas = privacy.at("dpas", default: ())
  let subprocessors = privacy.at("subprocessors", default: ())
  let retention-schedules = privacy.at("retention_schedules", default: ())

  let total = processing-records.len() + dpias.len() + subject-requests.len() + consents.len() + dpas.len() + subprocessors.len() + retention-schedules.len()
  if total == 0 { return }

  section-heading("Privacy & Data Protection")

  if processing-records.len() > 0 {
    subsection-heading("Records of Processing Activities (Art. 30 GDPR)")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "PROCESSING"),
        text(weight: 600, size: 8pt, "PURPOSE"),
        text(weight: 600, size: 8pt, "LAWFUL BASIS"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for r in processing-records {
        (
          text(size: 9pt, r.at("name", default: r.at("id", default: ""))),
          text(size: 8pt, r.at("purpose", default: "")),
          text(size: 8pt, font: font-mono, r.at("lawful_basis", default: "")),
          status-badge(r.at("status", default: "")),
        )
      }
    )
  }

  if dpias.len() > 0 {
    v(12pt)
    subsection-heading("Data Protection Impact Assessments")
    for d in dpias {
      anchor(d.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600, d.at("title", default: d.at("id", default: ""))),
          status-badge(d.at("status", default: "")))
        if d.at("processing_activity", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Activity: " + str(d.at("processing_activity", default: "")))
        }
        if d.at("risk_level", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Risk: " + str(d.at("risk_level", default: "")))
        }
        if d.at("conclusion", default: none) != none {
          v(4pt)
          text(size: 9pt, str(d.at("conclusion", default: "")))
        }
      })
    }
  }

  if subject-requests.len() > 0 {
    v(12pt)
    subsection-heading("Data-Subject Requests")
    table(
      columns: (auto, auto, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "ID"),
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "RECEIVED"),
        text(weight: 600, size: 8pt, "DEADLINE"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sr in subject-requests {
        (
          text(size: 8pt, font: font-mono, sr.at("id", default: "")),
          text(size: 8pt, sr.at("request_type", default: "")),
          text(size: 8pt, sr.at("received_date", default: "")),
          text(size: 8pt, sr.at("deadline", default: "")),
          status-badge(sr.at("status", default: "")),
        )
      }
    )
  }

  if subprocessors.len() > 0 {
    v(12pt)
    subsection-heading("Subprocessors")
    table(
      columns: (1fr, 1fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "PROVIDER"),
        text(weight: 600, size: 8pt, "PURPOSE"),
        text(weight: 600, size: 8pt, "JURISDICTION"),
        text(weight: 600, size: 8pt, "TRANSFER"),
      ),
      ..for sp in subprocessors {
        (
          text(size: 9pt, sp.at("name", default: "")),
          text(size: 8pt, sp.at("purpose", default: "")),
          text(size: 8pt, sp.at("jurisdiction", default: "")),
          text(size: 8pt, sp.at("transfer_mechanism", default: "")),
        )
      }
    )
  }

  if dpas.len() > 0 {
    v(12pt)
    subsection-heading("Data Processing Agreements")
    for dpa in dpas {
      anchor(dpa.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600, dpa.at("counterparty", default: dpa.at("id", default: ""))),
          status-badge(dpa.at("status", default: "")))
        if dpa.at("scope", default: none) != none {
          v(2pt)
          text(size: 9pt, str(dpa.at("scope", default: "")))
        }
        if dpa.at("effective_date", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Effective: " + str(dpa.at("effective_date", default: "")))
        }
      })
    }
  }

  if retention-schedules.len() > 0 {
    v(12pt)
    subsection-heading("Retention Schedules")
    for rs in retention-schedules {
      anchor(rs.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        text(size: 10pt, weight: 600, rs.at("name", default: rs.at("id", default: "")))
        if rs.at("data_category", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Category: " + str(rs.at("data_category", default: "")))
        }
        if rs.at("retention_period", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Period: " + str(rs.at("retention_period", default: "")))
        }
        if rs.at("legal_basis", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Basis: " + str(rs.at("legal_basis", default: "")))
        }
      })
    }
  }

  if consents.len() > 0 {
    v(12pt)
    subsection-heading("Standalone Consent Records")
    text(size: 9pt, fill: rgb(color-graphite),
      "Total recorded consents: " + str(consents.len()))
  }
}

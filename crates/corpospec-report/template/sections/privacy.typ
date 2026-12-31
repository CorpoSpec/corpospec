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
  let consents = privacy.at("consent_count", default: 0)
  let dpas = privacy.at("dpas", default: ())
  let subprocessors = privacy.at("subprocessors", default: ())
  let retention-schedules = privacy.at("retention_schedules", default: ())

  let total = processing-records.len() + dpias.len() + subject-requests.len() + consents + dpas.len() + subprocessors.len() + retention-schedules.len()
  if total == 0 { return }

  section-heading("Privacy & Data Protection")

  if processing-records.len() > 0 {
    subsection-heading("Records of Processing Activities (Art. 30 GDPR)")
    table(
      columns: (1fr, 2fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "PROCESSING"),
        text(weight: 600, size: 8pt, "PURPOSE"),
        text(weight: 600, size: 8pt, "LAWFUL BASIS"),
        text(weight: 600, size: 8pt, "ROLE"),
      ),
      ..for r in processing-records {
        (
          text(size: 9pt, r.at("activity_name")),
          text(size: 8pt, r.at("purpose", default: "")),
          text(size: 8pt, font: font-mono, r.at("lawful_basis", default: "")),
          text(size: 8pt, r.at("role")),
        )
      }
    )
  }

  if dpias.len() > 0 {
    v(12pt)
    subsection-heading("Data Protection Impact Assessments")
    for d in dpias {
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        let activity = d.at("activity")
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600, if activity == none { "Processing assessment" } else { activity }),
          status-badge(d.at("status", default: "").replace("_", " ")))
        v(4pt)
        text(size: 9pt, fill: rgb(color-graphite),
          str(d.risks) + " identified risks  /  reviewed " + d.last_reviewed
          + "  /  next review " + d.next_review_due)
      })
    }
  }

  if subject-requests.len() > 0 {
    v(12pt)
    subsection-heading("Data-Subject Requests")
    table(
      columns: (1fr, auto, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "TYPE"),
        text(weight: 600, size: 8pt, "RECEIVED"),
        text(weight: 600, size: 8pt, "DEADLINE"),
        text(weight: 600, size: 8pt, "RESPONDED"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for sr in subject-requests {
        (
          text(size: 8pt, sr.kind.replace("art_", "Art. ").replace("_adm", " automated decisions").replace("_", " ")),
          text(size: 8pt, sr.at("received_at", default: "")),
          text(size: 8pt, sr.at("deadline", default: "")),
          text(size: 8pt, if sr.responded_on == none { "—" } else { sr.responded_on }),
          status-badge(sr.at("status", default: "").replace("_", " ")),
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
          text(size: 8pt, sp.at("transfer_mechanism", default: "").replace("none_applicable", "Not applicable").replace("_", " ")),
        )
      }
    )
  }

  if dpas.len() > 0 {
    v(12pt)
    subsection-heading("Data Processing Agreements")
    for dpa in dpas {
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600, dpa.at("processor_name")),
          status-badge(dpa.at("status", default: "")))
        if dpa.at("subject_matter", default: none) != none {
          v(2pt)
          text(size: 9pt, str(dpa.at("subject_matter", default: "")))
        }
        if dpa.at("signed_on", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Signed " + str(dpa.at("signed_on", default: "")))
        }
      })
    }
  }

  if retention-schedules.len() > 0 {
    v(12pt)
    subsection-heading("Retention Schedules")
    for rs in retention-schedules {
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        text(size: 10pt, weight: 600, rs.at("name"))
        if rs.at("data_category", default: none) != none {
          linebreak()
          text(size: 8pt, fill: rgb(color-graphite), "Category: " + str(rs.at("data_category", default: "")))
        }
        v(4pt)
        text(size: 9pt, str(rs.at("retention_months")) + " months  /  " + rs.trigger.replace("_", " ")
          + "  /  " + rs.disposition.replace("_", " "))
        v(4pt)
        text(size: 8pt, fill: rgb(color-graphite), rs.at("citation"))
      })
    }
  }

  if consents > 0 {
    v(12pt)
    subsection-heading("Standalone Consent Records")
    text(size: 9pt, fill: rgb(color-graphite),
      "Records across all states: " + str(consents) + ". This count includes declined, withdrawn and expired decisions.")
  }
}

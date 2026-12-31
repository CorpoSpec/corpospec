// Current checkout only. This template receives no source documents.
#import "../theme.typ": *

#let render-field-register() = {
  let review = data.at("field_register")
  let ink = rgb("#102d43")
  let sea = rgb("#006759")
  let detail = rgb("#475d6b")
  let label(body) = text(size: 8pt, fill: detail, weight: 600, upper(body))
  section-heading("Private field register")
  block(width: 100%, fill: rgb("#eaf3f3"), inset: 14pt, radius: 4pt, {
    grid(columns: (1fr, 1fr, 1fr), gutter: 9pt,
      ..(("Documents", review.records), ("Record types", review.populated_types), ("Field rules", review.field_paths)).map(item => {
        label(item.first())
        v(4pt)
        text(font: font-display, weight: 650, size: 18pt, fill: ink, str(item.last()))
      }),
    )
  })
  set text(size: 9.5pt, fill: detail)
  [Current checkout, across all entities and dates. Counts cover registered documents. Repeated items contribute separate observations. Dates show local calendar days. Values show a single reading or a range. Type totals can reveal sensitive activity. A declared status does not establish an outcome.]
  v(5pt)
  [#review.summarized summary rules · #review.presence presence only · #review.withheld withheld. The register command lists every field decision. Optional fields may be absent.]
  let previous = none
  for entry in review.entries {
    if previous != entry.pillar {
      subsection-heading(upper(entry.pillar.slice(0, 1)) + entry.pillar.slice(1))
      previous = entry.pillar
    }
    let shown = entry.fields.filter(field => field.summary != none)
    let counts = entry.fields.filter(field => field.treatment == "presence" and field.records > 0).len()
    let tab = (
      table.header(
        table.cell(colspan: 2, fill: rgb("#f0f4f6"), {
          grid(columns: (1fr, auto), column-gutter: 12pt,
            text(size: 10pt, fill: ink, weight: 650, entry.schema),
            text(size: 9pt, fill: sea, weight: 600, str(entry.records) + if entry.records == 1 { " document" } else { " documents" }),
          )
        })
      ),
    )
    for field in shown {
      let path = field.path.replace("_", " ").replace(".", " / ")
      let excerpt = field.summary.replace("_", " ")
      tab.push(text(fill: detail, size: 8.5pt, path))
      tab.push(text(fill: ink, size: 9pt, excerpt))
    }
    tab.push(table.cell(colspan: 2, text(size: 8pt, fill: detail,
       str(shown.len()) + " of " + str(entry.summarized) + " summaries populated    ·    "
       + str(counts) + " of " + str(entry.presence) + " presence fields populated    ·    "
       + str(entry.withheld) + " withheld"
    )))
    table(columns: (42%, 58%), align: left + top, stroke: none,
      inset: (x: 7pt, y: 3.5pt), ..tab)
    v(3pt)
  }
}

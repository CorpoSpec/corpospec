// Dynamic theme derived from CorpoSpec brand data.
// All values are read from data.json at compile time.

#let data = json("data.json")

// --- Color extraction with fallbacks ---
#let brand-colors = data.at("brand", default: (:)).at("colors", default: none)
#let primary-palette = if brand-colors != none { brand-colors.at("primary_palette", default: ()) } else { () }
#let secondary-palette = if brand-colors != none { brand-colors.at("secondary_palette", default: ()) } else { () }
#let neutral-palette = if brand-colors != none { brand-colors.at("neutral_palette", default: ()) } else { () }
#let semantic-tokens = if brand-colors != none { brand-colors.at("semantic_tokens", default: (:)) } else { (:) }

// --- UI Token extraction (role-based, works across all companies) ---
#let ui-tokens = if brand-colors != none { brand-colors.at("ui_tokens", default: ()) } else { () }
#let light-tokens = {
  let found = ui-tokens.filter(t => t.at("mode", default: "") == "light")
  if found.len() > 0 { found.first() } else { (:) }
}
#let dark-tokens = {
  let found = ui-tokens.filter(t => t.at("mode", default: "") == "dark")
  if found.len() > 0 { found.first() } else { (:) }
}

#let token-or-palette(tokens, field, palette, index, fallback) = {
  let from-token = tokens.at(field, default: none)
  if from-token != none { from-token }
  else if palette.len() > index { palette.at(index).at("hex", default: fallback) }
  else { fallback }
}

// Primary colors
#let color-ink = token-or-palette(light-tokens, "text_primary", primary-palette, 0, "#1A365D")
#let color-cyan = token-or-palette(light-tokens, "border_focused", primary-palette, 1, "#3182CE")
#let color-amber = token-or-palette((:), "", primary-palette, 2, "#D97706")

// Secondary colors
#let color-midnight = token-or-palette(dark-tokens, "background_secondary", secondary-palette, 0, "#1A202C")
#let color-slate = token-or-palette(dark-tokens, "surface_elevated", secondary-palette, 1, "#2D3748")
#let color-steel = token-or-palette(dark-tokens, "border_default", secondary-palette, 2, "#4A5568")

// Neutral colors
#let color-graphite = token-or-palette(light-tokens, "text_secondary", neutral-palette, 0, "#4A5568")
#let color-silver = token-or-palette(light-tokens, "text_disabled", neutral-palette, 1, "#A0AEC0")
#let neutral-len = neutral-palette.len()
#let color-mist = token-or-palette(light-tokens, "border_default", neutral-palette, if neutral-len >= 3 { neutral-len - 3 } else { 0 }, "#E2E8F0")
#let color-ghost = token-or-palette(light-tokens, "background_secondary", neutral-palette, if neutral-len >= 2 { neutral-len - 2 } else { 0 }, "#EDF2F7")
#let color-white = token-or-palette(light-tokens, "background_primary", neutral-palette, if neutral-len >= 1 { neutral-len - 1 } else { 0 }, "#FFFFFF")

// Semantic colors
#let color-success = semantic-tokens.at("success", default: (:)).at("default_hex", default: "#15803D")
#let color-warning = semantic-tokens.at("warning", default: (:)).at("default_hex", default: "#D97706")
#let color-error = semantic-tokens.at("error", default: (:)).at("default_hex", default: "#B91C1C")
#let color-info = semantic-tokens.at("info", default: (:)).at("default_hex", default: "#3182CE")

// Data visualization palette
#let viz-colors = {
  let viz = if brand-colors != none { brand-colors.at("data_visualization", default: ()) } else { () }
  if viz.len() > 0 { viz.first().at("colors", default: ()) } else { () }
}
#let viz-palette = if viz-colors.len() >= 6 { viz-colors } else {
  ("#3182CE", "#D97706", "#15803D", "#B91C1C", "#A0AEC0", "#4A5568")
}

// --- Typography extraction ---
#let brand-typo = data.at("brand", default: (:)).at("typography", default: none)
#let families = if brand-typo != none { brand-typo.at("families", default: ()) } else { () }

#let find-family(role, fallback) = {
  let found = families.filter(f => role in f.at("roles", default: ()))
  if found.len() == 0 { return fallback }
  let family = found.first()
  if "available_fonts" in data {
    for font in (family.name,) + family.at("fallback_stack", default: ()) {
      if font in data.available_fonts { return font }
    }
    return fallback
  }
  family.name
}

// Fallbacks resolve to the bundled fonts (Inter, JetBrains Mono)
// which generate.rs loads as a second --font-path alongside the corpospec's
// brand/fonts, so meta/caption text never drops to a generic serif.
#let font-display = find-family("display", "Inter")
#let font-body = find-family("body", "Inter")
#let font-mono = find-family("mono", "JetBrains Mono")

// --- Reusable styles ---
#let accent-line = line(length: 100%, stroke: 2pt + rgb(color-cyan))
#let thin-rule = line(length: 100%, stroke: 0.5pt + rgb(color-mist))

// Section heading: creates a real Typst heading for TOC, styled via show rule in layout.typ
#let section-heading(title) = heading(level: 1, title)

#let subsection-heading(title) = heading(level: 2, title)

// --- PathRef linking ---
// Creates an invisible anchor at a data element for cross-referencing.
#let anchor(id) = {
  let lbl = id.replace("/", "--").replace("_", "-")
  [#metadata(id) #label(lbl)]
}

// Renders a PathRef as a clickable link if the anchor exists, otherwise styled text.
#let pathref(path) = {
  if path == none or path == "" { return [—] }
  let lbl = path.replace("/", "--").replace("_", "-")
  context {
    let matches = query(label(lbl))
    if matches.len() == 1 {
      link(label(lbl), text(font: font-mono, size: 9pt, fill: rgb(color-cyan), path))
    } else {
      text(font: font-mono, size: 9pt, fill: rgb(color-cyan), path)
    }
  }
}

// --- Component library ---

#let label-value(lbl, value) = {
  text(font: font-body, size: 9pt, weight: 500, fill: rgb(color-graphite), upper(lbl))
  linebreak()
  text(font: font-body, size: 11pt, fill: rgb(color-ink), str(value))
}

#let kpi-card(lbl, value, subtitle: none) = {
  block(
    width: 100%,
    inset: 12pt,
    radius: 4pt,
    fill: rgb(color-ghost),
    stroke: 0.5pt + rgb(color-mist),
    {
      text(font: font-body, size: 8pt, weight: 600, fill: rgb(color-graphite), upper(lbl))
      linebreak()
      text(font: font-display, size: 14pt, weight: 700, fill: rgb(color-ink), str(value))
      if subtitle != none {
        linebreak()
        text(font: font-body, size: 8pt, fill: rgb(color-graphite), str(subtitle))
      }
    }
  )
}

#let status-badge(status) = {
  let color = if status in ("active", "accepted", "implemented") { color-success }
    else if status in ("planned", "draft", "proposed", "pre-incorporation") { color-amber }
    else if status in ("closed", "cancelled", "deprecated", "superseded") { color-graphite }
    else if status in ("departed", "terminated", "dissolved", "expired") { color-error }
    else { color-graphite }
  box(
    inset: (x: 6pt, y: 2pt),
    radius: 3pt,
    fill: rgb(color).lighten(85%),
    text(font: font-body, size: 8pt, weight: 600, fill: rgb(color), upper(str(status)))
  )
}

#let risk-badge(level) = {
  let color = if level == "low" { color-success }
    else if level == "medium" { color-amber }
    else if level == "high" { color-error }
    else { color-error }
  box(
    inset: (x: 6pt, y: 2pt),
    radius: 3pt,
    fill: rgb(color).lighten(85%),
    text(font: font-body, size: 8pt, weight: 600, fill: rgb(color), upper(str(level)))
  )
}

#let priority-indicator(priority) = {
  let color = if priority == "high" { color-error }
    else if priority == "medium" { color-amber }
    else { color-graphite }
  text(fill: rgb(color), weight: 600, size: 9pt, upper(str(priority)))
}

// Convert any value to string (Typst str() does not accept booleans)
#let to-str(v) = {
  if type(v) == bool { if v { "true" } else { "false" } }
  else { str(v) }
}

// Format large numbers with commas
#let fmt-number(n) = {
  let v = float(n)
  let negative = v < 0
  let parts = str(calc.abs(v)).split(".")
  if str(v).contains("e") { return str(v) }
  let s = parts.first()
  let digits = s.clusters()
  let len = digits.len()
  let formatted = ""
  for i in range(len) {
    if i > 0 and calc.rem(len - i, 3) == 0 { formatted = formatted + "," }
    formatted = formatted + digits.at(i)
  }
  if parts.len() > 1 { formatted += "." + parts.last() }
  if negative { "-" + formatted } else { formatted }
}

// Resolve the entity's functional currency from the top-level `data`
// dictionary. Used as a non-silent fallback for sections whose source YAML
// does not carry a per-document currency; the sole last-resort default is
// USD when the required `entity.functional_currency` is missing.
#let entity-currency = {
  let entity = data.at("entities", default: ()).at(0, default: (:))
  if type(entity) == dictionary {
    entity.at("functional_currency", default: "USD")
  } else {
    "USD"
  }
}

// Format currency. `currency` is required — callers must resolve it from
// their source data or from the entity's functional currency.
#let fmt-currency(amount, currency: entity-currency) = {
  let prefix = if currency == "USD" { "$" }
    else if currency == "EUR" { "\u{20AC}" }
    else if currency == "GBP" { "\u{A3}" }
    else if currency == "CHF" { "CHF " }
    else { currency + " " }
  if amount < 0 { "-" + prefix + fmt-number(calc.abs(amount)) }
  else { prefix + fmt-number(amount) }
}

// Format large values with B/M/K suffix
#let fmt-compact(n) = {
  let v = float(n)
  if v >= 1000000000 { str(calc.round(v / 1000000000, digits: 1)) + "B" }
  else if v >= 1000000 { str(calc.round(v / 1000000, digits: 1)) + "M" }
  else if v >= 1000 { str(calc.round(v / 1000, digits: 1)) + "K" }
  else { str(calc.round(v, digits: 0)) }
}

// Progress bar
#let progress-bar(current, target, width: 100%, height: 8pt) = {
  let pct = if float(target) > 0 { calc.min(float(current) / float(target), 1.0) } else { 0.0 }
  let bar-color = if pct >= 1.0 { color-success } else if pct >= 0.7 { color-cyan } else { color-amber }
  box(width: width, height: height, radius: 4pt, fill: rgb(color-mist), clip: true,
    box(width: pct * 100% , height: height, fill: rgb(bar-color))
  )
}


// Keep summary snapshots separate from scoped intervals, even on the same day.
#let metric-table() = {
  let readings = data.at("metric_readings", default: (:))
  let measured = data.metrics.filter(m => m.id in readings)
  let intervals = data.at("metric_intervals", default: (:))
  let rows = intervals.at("rows", default: ())
  let missing = intervals.at("unavailable", default: ())
  let head(labels) = table.header(..labels.map(h => text(weight: 600, size: 8pt, upper(h))))
  let stripe(_, y) = if calc.even(y) { rgb(color-ghost) }
  let cell(value) = text(size: 9pt, value)

  if measured.len() > 0 {
    subsection-heading("Latest snapshots")
    table(
      columns: (1fr, auto, auto, auto, auto),
      inset: 6pt, stroke: none, align: (left, left, left, right, right), fill: stripe,
      head(("Metric", "Unit", "Frequency", "As of", "Reading")),
      ..for m in measured {
        let r = readings.at(m.id)
        let correction = r.at("restated_on", default: none)
        let stamp = if correction == none { r.as_of } else { r.as_of + "\nRevised " + correction }
        (cell(m.name), cell(r.at("unit", default: m.unit)), cell(m.frequency), cell(stamp), cell(fmt-number(r.value)))
      }
    )
    text(size: 8pt, fill: rgb(color-graphite), "Latest complete snapshot per metric. Missing units use the definition. Custom labels are withheld.")
  }

  if rows.len() > 0 {
    subsection-heading("Observed intervals")
    table(
      columns: (1fr, auto, auto, auto, auto), inset: 5pt, stroke: none, fill: stripe,
      align: (left, left, left, left, right),
      head(("Metric", "Start", "End", "Recorded", "Reading or count")),
      ..for row in rows {
        (cell(data.metrics.at(row.index).name), cell(row.start), cell(row.end),
          cell(row.recorded_on), cell(row.display))
      }
    )
    if intervals.has_scoped {
      text(size: 8pt, fill: rgb(color-graphite),
        "Scoped counts show how many records cover each interval. Values and scope details are private.")
    }
    if intervals.at("late", default: false) {
      parbreak()
      text(size: 8pt, fill: rgb(color-graphite),
        "Some observations were recorded after the reporting period.")
    }
  }

  if missing.len() > 0 {
    subsection-heading("Metrics without a complete reading")
    table(
      columns: (1fr, auto, auto, auto, auto), inset: 5pt, stroke: none, fill: stripe,
      head(("Metric", "Unit", "Frequency", "Direction", "Coverage")),
      ..for record in missing {
        let m = data.metrics.at(record.index)
        (cell(m.name), cell(m.unit), cell(m.frequency), cell(m.direction),
          cell(if record.outside { "Outside window" } else { "No reading on file" }))
      }
    )
  }
}

#let kr-progress(kr) = {
  let start = kr.at("start_value", default: none)
  if start != none and start != kr.target_value {
    (kr.current_value - start) / (kr.target_value - start)
  }
}

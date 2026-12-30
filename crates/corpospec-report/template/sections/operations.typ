// Operations.
//
// Surfaces the service catalog, SLAs, SOPs, runbooks, processes,
// incidents, change requests, releases, API endpoints, and feature
// flags that describe how the company runs day-to-day. Renders only
// the subsections that have data.
#import "../theme.typ": *

#let render-operations() = {
  let ops = data.at("operations", default: (:))
  let services = ops.at("services", default: ())
  let slas = ops.at("slas", default: ())
  let sops = ops.at("sops", default: ())
  let runbooks = ops.at("runbooks", default: ())
  let processes = ops.at("processes", default: ())
  let incidents = ops.at("incidents", default: ())
  let changes = ops.at("change_requests", default: ())
  let releases = ops.at("releases", default: ())
  let endpoints = ops.at("api_endpoints", default: ())
  let flags = ops.at("feature_flags", default: ())

  let total = services.len() + slas.len() + sops.len() + runbooks.len() + processes.len() + incidents.len() + changes.len() + releases.len() + endpoints.len() + flags.len()
  if total == 0 { return }

  section-heading("Operations")

  if services.len() > 0 {
    subsection-heading("Service Catalog")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "SERVICE"),
        text(weight: 600, size: 8pt, "TIER"),
        text(weight: 600, size: 8pt, "OWNER"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for s in services {
        (
          text(size: 9pt, s.at("name", default: s.at("id", default: ""))),
          text(size: 8pt, s.at("tier", default: "")),
          text(size: 8pt, font: font-mono, s.at("owner", default: "")),
          status-badge(s.at("status", default: "")),
        )
      }
    )
  }

  if slas.len() > 0 {
    v(12pt)
    subsection-heading("Service-Level Agreements")
    for sla in slas {
      anchor(sla.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        text(size: 10pt, weight: 600, sla.at("name", default: sla.at("id", default: "")))
        if sla.at("service", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Service: ")
          pathref(str(sla.at("service", default: "")))
        }
        let slos = sla.at("slos", default: ())
        if slos.len() > 0 {
          v(4pt)
          for slo in slos {
            text(size: 8pt, sym.bullet + " ")
            text(size: 8pt, font: font-mono, slo.at("key", default: ""))
            text(size: 8pt, " — target ")
            text(size: 8pt, weight: 500, str(slo.at("target_pct", default: "")) + "%")
            if slo.at("window", default: none) != none {
              text(size: 8pt, fill: rgb(color-graphite), " over " + str(slo.at("window", default: "")))
            }
            linebreak()
          }
        }
        if sla.at("effective_from", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite),
            "Effective: " + str(sla.at("effective_from", default: ""))
            + (if sla.at("effective_to", default: none) != none { " — " + str(sla.at("effective_to", default: "")) } else { "" }))
        }
      })
    }
  }

  if sops.len() > 0 {
    v(12pt)
    subsection-heading("Standard Operating Procedures")
    for sop in sops {
      anchor(sop.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600, sop.at("name", default: sop.at("id", default: ""))),
          status-badge(sop.at("status", default: "")))
        if sop.at("objective", default: none) != none {
          v(2pt)
          text(size: 9pt, str(sop.at("objective", default: "")))
        }
        let steps = sop.at("steps", default: ())
        if steps.len() > 0 {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), str(steps.len()) + " step" + (if steps.len() == 1 { "" } else { "s" }))
        }
      })
    }
  }

  if runbooks.len() > 0 {
    v(12pt)
    subsection-heading("Runbooks")
    for rb in runbooks {
      anchor(rb.at("id", default: ""))
      block(width: 100%, inset: 10pt, radius: 4pt, stroke: 0.5pt + rgb(color-mist), below: 8pt, {
        grid(columns: (1fr, auto),
          text(size: 10pt, weight: 600, rb.at("name", default: rb.at("id", default: ""))),
          status-badge(rb.at("status", default: "")))
        if rb.at("trigger", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Trigger: " + str(rb.at("trigger", default: "")))
        }
        if rb.at("trigger_summary", default: none) != none {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Details: " + str(rb.at("trigger_summary", default: "")))
        }
      })
    }
  }

  if processes.len() > 0 {
    v(12pt)
    subsection-heading("Processes")
    for p in processes {
      anchor(p.at("id", default: ""))
      text(size: 9pt, sym.bullet + " " + p.at("name", default: p.at("id", default: "")))
      if p.at("owner", default: none) != none {
        text(size: 8pt, fill: rgb(color-graphite), " (owner ")
        pathref(str(p.at("owner", default: "")))
        text(size: 8pt, fill: rgb(color-graphite), ")")
      }
      linebreak()
    }
  }

  if endpoints.len() > 0 {
    v(12pt)
    subsection-heading("API Endpoints")
    table(
      columns: (auto, 1fr, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "METHOD"),
        text(weight: 600, size: 8pt, "PATH"),
        text(weight: 600, size: 8pt, "AUTH"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for ep in endpoints {
        (
          text(size: 8pt, font: font-mono, ep.at("method", default: "")),
          text(size: 8pt, font: font-mono, ep.at("path", default: "")),
          text(size: 8pt, ep.at("auth_required", default: "")),
          status-badge(ep.at("status", default: "")),
        )
      }
    )
  }

  if incidents.len() > 0 {
    v(12pt)
    subsection-heading("Recent Incidents")
    table(
      columns: (1fr, 1.5fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "ID"),
        text(weight: 600, size: 8pt, "TITLE"),
        text(weight: 600, size: 8pt, "SEVERITY"),
        text(weight: 600, size: 8pt, "DETECTED"),
        text(weight: 600, size: 8pt, "STATUS"),
      ),
      ..for inc in incidents {
        (
          text(size: 8pt, font: font-mono, inc.at("id", default: "")),
          text(size: 9pt, inc.at("title", default: "")),
          text(size: 8pt, inc.at("severity", default: "")),
          text(size: 8pt, inc.at("detected_at", default: "")),
          status-badge(inc.at("status", default: "")),
        )
      }
    )
  }

  if changes.len() > 0 or releases.len() > 0 {
    v(12pt)
    subsection-heading("Change & Release Discipline")
    text(size: 9pt, fill: rgb(color-graphite),
      str(changes.len()) + " change request" + (if changes.len() == 1 { "" } else { "s" })
      + ", " + str(releases.len()) + " release record" + (if releases.len() == 1 { "" } else { "s" }))
  }

  if flags.len() > 0 {
    v(12pt)
    subsection-heading("Feature Flags")
    table(
      columns: (1fr, auto, auto, auto),
      inset: 8pt,
      stroke: 0.5pt + rgb(color-mist),
      fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
      table.header(
        text(weight: 600, size: 8pt, "FLAG"),
        text(weight: 600, size: 8pt, "KIND"),
        text(weight: 600, size: 8pt, "STATE"),
        text(weight: 600, size: 8pt, "OWNER"),
      ),
      ..for f in flags {
        (
          text(size: 8pt, font: font-mono, f.at("key", default: "")),
          text(size: 8pt, to-str(f.at("kind", default: ""))),
          text(size: 8pt, to-str(f.at("state", default: ""))),
          text(size: 8pt, font: font-mono, f.at("owner", default: "")),
        )
      }
    )
  }
}

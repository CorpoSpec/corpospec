// Integrations section
#import "../theme.typ": *

#let render-integrations() = {
  let integrations = data.at("integrations", default: ())
  if integrations.len() == 0 { return }

  section-heading("Integrations")

  // Summary table
  table(
    columns: (1fr, auto, auto, auto, auto),
    inset: 8pt,
    stroke: 0.5pt + rgb(color-mist),
    fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
    table.header(
      text(weight: 600, size: 8pt, "NAME"),
      text(weight: 600, size: 8pt, "SYSTEM"),
      text(weight: 600, size: 8pt, "TYPE"),
      text(weight: 600, size: 8pt, "AUTH"),
      text(weight: 600, size: 8pt, "STATUS"),
    ),
    ..for integ in integrations {
      let port = integ.at("input_port", default: none)
      let auth = if port != none { port.at("authentication", default: "--") } else { "--" }
      (
        text(size: 9pt, integ.at("name", default: "")),
        text(size: 9pt, integ.at("system", default: "")),
        text(size: 9pt, integ.at("type", default: "")),
        text(size: 9pt, str(auth)),
        status-badge(integ.at("status", default: "")),
      )
    }
  )

  v(8pt)

  // Detailed cards
  for integ in integrations {
    anchor(integ.at("id", default: ""))

    block(
      width: 100%,
      inset: 10pt,
      radius: 4pt,
      stroke: 0.5pt + rgb(color-mist),
      below: 8pt,
      {
        grid(
          columns: (1fr, auto),
          {
            text(size: 10pt, weight: 600, integ.at("name", default: ""))
            h(8pt)
            text(size: 9pt, fill: rgb(color-graphite), integ.at("system", default: "") + " (" + integ.at("type", default: "") + ")")
          },
          status-badge(integ.at("status", default: "")),
        )

        // Input port
        let port = integ.at("input_port", default: none)
        if port != none {
          v(6pt)
          text(size: 9pt, weight: 500, "Input Port: ")
          text(size: 9pt, port.at("name", default: ""))
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite),
            "Protocol: " + port.at("protocols", default: ((kind: "unspecified"),)).map(p => p.at("name", default: p.kind)).join(", ")
            + " | Auth: " + port.at("authentication", default: ""))
          if port.at("endpoint", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), " | Endpoint: " + str(port.at("endpoint", default: "")))
          }
          if port.at("version", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), " | Version: " + str(port.at("version", default: "")))
          }
        }

        // Data contract
        let contract = integ.at("data_contract", default: none)
        if contract != none {
          v(6pt)
          text(size: 9pt, weight: 500, "Data Contract")
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Owner: ")
          pathref(str(contract.at("owner", default: "")))

          // Freshness
          let fresh = contract.at("freshness", default: (:))
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite),
            "Schedule: " + fresh.at("schedule", default: "")
            + " | Max staleness: " + str(fresh.at("max_staleness_minutes", default: 0)) + " min")

          // Schema fields
          let schema = contract.at("schema", default: (:))
          let fields = schema.at("fields", default: ())
          if fields.len() > 0 {
            v(4pt)
            text(size: 8pt, weight: 500, "Schema Fields:")
            v(2pt)
            table(
              columns: (1fr, auto, auto, auto),
              inset: 4pt,
              stroke: 0.5pt + rgb(color-mist),
              fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
              table.header(
                text(weight: 600, size: 7pt, "FIELD"),
                text(weight: 600, size: 7pt, "TYPE"),
                text(weight: 600, size: 7pt, "REQUIRED"),
                text(weight: 600, size: 7pt, "ENUM"),
              ),
              ..for f in fields {
                (
                  text(size: 7pt, font: font-mono, f.at("name", default: "")),
                  text(size: 7pt, f.at("type", default: "")),
                  text(size: 7pt, to-str(f.at("required", default: false))),
                  text(size: 7pt, f.at("enum", default: ()).join(", ")),
                )
              }
            )
          }

          // Quality
          let quality = contract.at("quality", default: none)
          if quality != none {
            v(4pt)
            if quality.at("completeness", default: none) != none {
              text(size: 8pt, "Completeness: " + str(quality.at("completeness", default: 0)) + "%")
              h(8pt)
            }
            let uniq = quality.at("uniqueness", default: ())
            if uniq.len() > 0 {
              text(size: 8pt, "Unique on: " + uniq.join(", "))
            }
          }

          // SLA
          let sla = contract.at("sla", default: none)
          if sla != none {
            v(2pt)
            if sla.at("availability", default: none) != none {
              text(size: 8pt, "SLA: " + str(sla.at("availability", default: 0)) + "% availability")
            }
            if sla.at("support_response_hours", default: none) != none {
              text(size: 8pt, " | Support response: " + str(sla.at("support_response_hours", default: 0)) + "h")
            }
          }
        }

        // Pipeline
        let pipeline = integ.at("pipeline", default: none)
        if pipeline != none {
          v(6pt)
          text(size: 9pt, weight: 500, "Pipeline")
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Date field: ")
          text(size: 9pt, font: font-mono, pipeline.at("date_field", default: ""))

          let mappings = pipeline.at("mappings", default: ())
          if mappings.len() > 0 {
            v(4pt)
            table(
              columns: (1fr, 1fr, auto, auto, auto),
              inset: 4pt,
              stroke: 0.5pt + rgb(color-mist),
              fill: (_, y) => if y == 0 { rgb(color-ghost) } else { none },
              table.header(
                text(weight: 600, size: 7pt, "SOURCE"),
                text(weight: 600, size: 7pt, "TARGET"),
                text(weight: 600, size: 7pt, "AGGREGATION"),
                text(weight: 600, size: 7pt, "BREAKDOWN"),
                text(weight: 600, size: 7pt, "DENOMINATOR"),
              ),
              ..for m in mappings {
                (
                  text(size: 7pt, font: font-mono, m.at("source_field", default: "")),
                  text(size: 7pt, { pathref(str(m.at("target", default: ""))) }),
                  text(size: 7pt, m.at("aggregation", default: "")),
                  text(size: 7pt, str(m.at("breakdown_by", default: "--"))),
                  text(size: 7pt, str(m.at("denominator_field", default: "--"))),
                )
              }
            )
          }
        }

        // Outputs — linked
        let outputs = integ.at("outputs", default: ())
        if outputs.len() > 0 {
          v(4pt)
          text(size: 8pt, fill: rgb(color-graphite), "Outputs: ")
          for (j, o) in outputs.enumerate() {
            if j > 0 { text(size: 8pt, ", ") }
            pathref(str(o))
          }
        }

        // Related decisions — linked
        let rel = integ.at("related_decisions", default: ())
        if rel.len() > 0 {
          v(2pt)
          text(size: 8pt, fill: rgb(color-graphite), "Related BDRs: ")
          for (j, r) in rel.enumerate() {
            if j > 0 { text(size: 8pt, ", ") }
            pathref(str(r))
          }
        }
      }
    )
  }
}

// ==========================================================================
// B2C extensions
//
// Typed connector configurations (AdMob, AppStoreConnect, Google Play, Supabase,
// Sportmonks, GitHub) and secret bindings. Rendered as inline sub-sections when
// an integration record carries a `typed_config:` or `secret_bindings:` block.
// ==========================================================================

#let render-secret-bindings(integration) = {
  let bindings = integration.at("secret_bindings", default: ())
  if bindings.len() == 0 { return }
  text(size: 7.5pt, weight: 500, "Secret bindings")
  linebreak()
  for b in bindings {
    text(size: 7pt, weight: 500, b.at("env_var", default: "—"))
    let source = b.at("source", default: (:))
    let kind = source.at("kind", default: "")
    text(size: 7pt, fill: rgb(color-graphite), " · source=" + str(kind))
    if source.at("reference", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite), " (" + str(source.at("reference", default: "")) + ")")
    }
    text(size: 7pt, fill: rgb(color-graphite), " · role=" + str(b.at("role", default: "")))
    linebreak()
    if b.at("notes", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite), "  " + str(b.at("notes", default: "")))
      linebreak()
    }
  }
}

#let render-typed-config(integration) = {
  let cfg = integration.at("typed_config", default: none)
  if cfg == none { return }
  let kind = cfg.at("kind", default: "")
  text(size: 7.5pt, weight: 500, "Typed config · " + str(kind))
  linebreak()

  // AdMob
  if cfg.at("publisher_id", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Publisher id: " + str(cfg.at("publisher_id", default: "")))
    linebreak()
  }
  if cfg.at("ios_app_id", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "iOS app id: " + str(cfg.at("ios_app_id", default: "")))
    linebreak()
  }
  if cfg.at("android_app_id", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Android app id: " + str(cfg.at("android_app_id", default: "")))
    linebreak()
  }
  let units = cfg.at("ad_units", default: ())
  for u in units {
    text(size: 7pt, fill: rgb(color-graphite),
      sym.bullet + " " + str(u.at("format", default: "")) + "/" + str(u.at("platform", default: ""))
      + " → " + str(u.at("unit_id", default: "")))
    linebreak()
  }
  if cfg.at("kill_switch_flag", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "Kill-switch flag: " + str(cfg.at("kill_switch_flag", default: "")))
    linebreak()
  }
  let skad = cfg.at("skadnetwork_ids", default: ())
  if skad.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite), "SKAdNetwork ids: " + str(skad.len()))
    linebreak()
  }
  if cfg.at("att_copy_ios", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "ATT copy (iOS): " + str(cfg.at("att_copy_ios", default: "")))
    linebreak()
  }

  // App Store Connect
  if cfg.at("team_id", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Team id: " + str(cfg.at("team_id", default: "")))
    linebreak()
  }
  if cfg.at("bundle_id", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Bundle id: " + str(cfg.at("bundle_id", default: "")))
    linebreak()
  }
  if cfg.at("app_name", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "App name: " + str(cfg.at("app_name", default: "")))
    linebreak()
  }
  if cfg.at("fastlane_path", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Fastlane: " + str(cfg.at("fastlane_path", default: "")))
    linebreak()
  }
  if cfg.at("ci_workflow_ref", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "CI workflow: " + str(cfg.at("ci_workflow_ref", default: "")))
    linebreak()
  }

  // Google Play
  if cfg.at("package_name", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Package: " + str(cfg.at("package_name", default: "")))
    linebreak()
  }
  if cfg.at("min_sdk", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Min SDK: " + str(cfg.at("min_sdk", default: "")))
    linebreak()
  }
  if cfg.at("target_sdk", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Target SDK: " + str(cfg.at("target_sdk", default: "")))
    linebreak()
  }
  if cfg.at("compile_sdk", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Compile SDK: " + str(cfg.at("compile_sdk", default: "")))
    linebreak()
  }
  let age = cfg.at("age_signals", default: ())
  if age.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite), "Age signals: " + age.join(", "))
    linebreak()
  }

  // Supabase
  if cfg.at("project_ref", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Project ref: " + str(cfg.at("project_ref", default: "")))
    linebreak()
  }
  if cfg.at("project_id", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Project id: " + str(cfg.at("project_id", default: "")))
    linebreak()
  }
  if cfg.at("region", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Region: " + str(cfg.at("region", default: "")))
    linebreak()
  }
  if cfg.at("postgres_major", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Postgres: " + str(cfg.at("postgres_major", default: "")))
    linebreak()
  }
  let auth = cfg.at("auth_model", default: none)
  if auth != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "Auth: " + str(auth.at("method", default: "")))
    let providers = auth.at("providers", default: ())
    if providers.len() > 0 {
      text(size: 7pt, fill: rgb(color-graphite), " (" + providers.join(", ") + ")")
    }
    linebreak()
  }
  if cfg.at("jwt_expiry_secs", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "JWT expiry: " + str(cfg.at("jwt_expiry_secs", default: "")) + "s")
    linebreak()
  }
  if cfg.at("realtime_enabled", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Realtime: " + str(cfg.at("realtime_enabled", default: "")))
    linebreak()
  }
  if cfg.at("storage_enabled", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "Storage: " + str(cfg.at("storage_enabled", default: "")))
    linebreak()
  }
  if cfg.at("rls_enabled", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite), "RLS: " + str(cfg.at("rls_enabled", default: "")))
    linebreak()
  }

  // Sportmonks
  if cfg.at("api_token_env_var", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "API token env var: " + str(cfg.at("api_token_env_var", default: "")))
    linebreak()
  }
  if cfg.at("rate_limit_policy", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      "Rate limits: " + str(cfg.at("rate_limit_policy", default: "")))
    linebreak()
  }
  let flags = cfg.at("kill_switch_flags", default: ())
  if flags.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite), "Kill-switch flags: " + flags.join(", "))
    linebreak()
  }

  // GitHub
  if cfg.at("repo", default: none) != none {
    text(size: 7pt, fill: rgb(color-graphite),
      str(cfg.at("owner", default: "")) + "/" + str(cfg.at("repo", default: "")))
    if cfg.at("default_branch", default: none) != none {
      text(size: 7pt, fill: rgb(color-graphite),
        " · branch=" + str(cfg.at("default_branch", default: "")))
    }
    linebreak()
  }
  let topics = cfg.at("topics", default: ())
  if topics.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite), "Topics: " + topics.join(", "))
    linebreak()
  }
  let workflows = cfg.at("ci_workflows", default: ())
  if workflows.len() > 0 {
    text(size: 7pt, fill: rgb(color-graphite), "CI workflows: " + str(workflows.len()))
    linebreak()
  }
}

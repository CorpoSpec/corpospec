// Only the data-room appendix receives these projections. The loader replaces
// resource locations and binding details with declaration counts or booleans.
#let register-cells(slug, record, row, group) = {
  let cells = row("Product", record.at("product", default: none))
  let money(v) = if v != none { str(v.at("amount")) + " " + v.at("currency") }
  if slug == "bank-account" {
    for a in record.at("accounts") {
      cells += group(a.at("name") + " · " + a.at("currency"))
      cells += row("Type", a.at("type"))
      cells += row("Current status", a.at("status"))
      cells += row("Opened", a.at("opened", default: none))
      cells += row("Closed", a.at("closed", default: none))
    }
  } else if slug == "cash-position" {
    cells += row("Position date", record.at("as_of"))
    cells += row("Prepared", record.at("generated_at"))
    for entry in record.at("total_by_currency") {
      cells += row("Native balance", money(entry))
    }
    cells += row("Reporting total", money(record.at("total_reporting_currency")))
    cells += row("Restricted cash", money(record.at("restricted_cash_total", default: none)))
    cells += row("Reported runway (months)", record.at("runway_months_at_position", default: none))
    cells += row("Trial balance", record.at("trial_balance", default: none))
    for entry in record.at("journal_entries", default: ()) {
      cells += row("Linked journal", entry)
    }
  } else if slug == "board" {
    cells += row("Board", record.at("name", default: none))
    cells += row("As of", record.at("as_of", default: none))
    for member in record.at("members") {
      cells += row("Role", member.at("role"))
      cells += row("Appointed", member.at("appointed", default: none))
      cells += row("Term ends", member.at("term_end_date", default: none))
    }
  } else if slug == "control" {
    cells += row("Control", record.at("control_id"))
    cells += row("Catalog", record.at("catalog"))
    cells += row("Title", record.at("title"))
    cells += row("Current status", record.at("status"))
    cells += row("Last assessment", record.at("last_assessed", default: none))
  } else if slug == "privacy-classification" {
    cells += row("Declared as of", record.at("as_of"))
    cells += row("COPPA flag", record.at("coppa"))
    cells += row("GDPR-K flag", record.at("gdpr_kids"))
    cells += row("GDPR-K minimum age", record.at("gdpr_k_minimum_age", default: none))
    cells += row("Store rating", record.at("app_store_content_rating", default: none))
    cells += row("Ad category filter", record.at("admob_category_filter", default: none))
    cells += row("Policy", record.at("policy", default: none))
    cells += row("Related decisions", record.at("related_decisions", default: ()))
    let gate = record.at("age_gate", default: none)
    if gate != none {
      cells += row("Minimum age", gate.at("minimum_age"))
      cells += row("Gated surfaces", gate.at("gated_surfaces", default: ()))
      cells += row("Failure handling", gate.at("failure_behaviour", default: none))
      let method = gate.at("verification")
      cells += row("Verification", method.at("kind"))
      cells += row("Provider declared", method.at("provider", default: none))
      cells += row("Flow declared", method.at("flow", default: none))
    }
  } else if slug == "integration" {
    cells += row("Integration", record.at("name"))
    cells += row("Current status", record.at("status"))
    cells += row("Connector family", record.at("connector_kind", default: none))
    cells += row("Credential bindings", record.at("bindings"))
    cells += row("Endpoint declared", record.at("endpoint"))
  } else if slug == "sponsorship" {
    cells += row("Campaign", record.at("title"))
    cells += row("Channel", record.at("channel"))
    cells += row("Current status", record.at("status"))
    cells += row("Starts", record.at("period").at("start"))
    cells += row("Ends", record.at("period").at("end", default: none))
    cells += row("Agreed value", money(record.at("deal_value")))
    cells += row("Associated videos", record.at("linked_videos"))
    cells += row("Revenue stream", record.at("associated_revenue_stream", default: none))
  } else if slug == "video" {
    cells += row("Title", record.at("title"))
    cells += row("Channel", record.at("channel"))
    cells += row("Published (UTC)", record.at("published_at"))
    cells += row("Paid placement declared", record.at("has_paid_product_placement"))
    cells += row("Snapshot (UTC)", record.at("synced_at"))
    cells += row("View count", record.at("view_count") + " lifetime views at sync")
  } else if slug == "brand-voice" {
    for dimension in record.at("dimensions") {
      cells += row(dimension.at("name"), dimension.at("definition"))
    }
  } else if slug == "brand-asset-catalog" {
    for asset in record.at("assets") {
      cells += group(asset.at("slug") + " · " + asset.at("kind"))
      cells += row("Role", asset.at("role"))
      cells += row("File declared", asset.at("file_ref"))
      cells += row("Recorded uses", asset.at("used_in"))
    }
  } else if slug == "brand-iconography" {
    cells += row("System", record.at("name"))
    let grid = record.at("grid")
    cells += row("Base size (px)", grid.at("base_size_px"))
    cells += row("Padding (px)", grid.at("padding_px", default: none))
    cells += row("Keylines", grid.at("keyline_shapes", default: ()))
    cells += row("Source file count", record.at("source_files"))
    cells += row("Color usage", record.at("color_usage", default: none))
    cells += row("Avoid", record.at("anti_patterns", default: ()))
    for variant in record.at("variants") {
      cells += group(variant.at("name") + " · " + variant.at("slug"))
      cells += row("Style", variant.at("style"))
      cells += row("Weight", variant.at("weight"))
      cells += row("Stroke (px)", variant.at("stroke_width_px", default: none))
      cells += row("Corner radius (px)", variant.at("corner_radius_px", default: none))
      cells += row("Uses", variant.at("use_cases", default: ()))
    }
  } else if slug == "brand-photography" {
    cells += row("Guide", record.at("name"))
    cells += row("Style", record.at("style"))
    cells += row("Subject matter", record.at("subject_matter", default: ()))
    cells += row("Color treatment", record.at("color_treatment", default: none))
    cells += row("Avoid", record.at("prohibited", default: ()))
    cells += row("Sample count", record.at("sample_assets"))
    for rule in record.at("composition_rules") {
      cells += row("Composition", rule.at("rule"))
      cells += row("Reason", rule.at("rationale", default: none))
    }
  } else if slug == "product-lifecycle" {
    cells += row("Mode", record.at("mode"))
    for step in record.at("milestones") {
      cells += group(step.at("date") + " · " + step.at("name"))
      cells += row("Description", step.at("description", default: none))
      for flip in step.at("flag_flips") {
        cells += row("Flag", flip.at("flag"))
        cells += row("New value", flip.at("to_value"))
      }
      for toggle in step.at("integration_toggles") {
        cells += row("Integration", toggle.at("integration"))
        cells += row("Status", toggle.at("status"))
      }
    }
    for item in record.at("wind_down_checklist", default: ()) {
      cells += row("Wind down", item)
    }
  } else if slug == "product-feature-flags" {
    for flag in record.at("flags") {
      cells += group(flag.at("name"))
      cells += row("Effective", flag.at("effective_date", default: none))
      cells += row("Default", flag.at("default_value"))
      cells += row("Current", flag.at("current_value"))
      cells += row("Consumers", flag.at("consumers", default: ()))
      cells += row("Kill switch targets", flag.at("kill_switch_for"))
      let backend = flag.at("backend", default: none)
      if backend != none {
        cells += row("Backend", backend.at("kind"))
        cells += row("Table declared", backend.at("table"))
      }
    }
  } else if slug == "product-aso" {
    for (name, entry) in (("App Store", record.at("app_store", default: none)), ("Play Store", record.at("play_store", default: none))) {
      if entry == none { continue }
      cells += group(name + " · " + entry.at("name"))
      cells += row("Subtitle", entry.at("subtitle", default: none))
      cells += row("Short description", entry.at("short_description", default: none))
      cells += row("Description", entry.at("full_description"))
      cells += row("Category", entry.at("category"))
      cells += row("Keywords", entry.at("keywords", default: ()))
      cells += row("Age rating", entry.at("age_rating", default: none))
      cells += row("Content rating", entry.at("content_rating", default: none))
      cells += row("Territories", entry.at("territories", default: ()))
      cells += row("Promotion", entry.at("promotional_text", default: none))
      cells += row("Screenshot count", entry.at("screenshots"))
      cells += row("Graphic declared", entry.at("feature_graphic"))
    }
  } else if slug == "product-localization" {
    cells += row("Default language", record.at("default_language"))
    for locale in record.at("locales") {
      cells += group(locale.at("code") + " · " + locale.at("native_name"))
      cells += row("Scope", locale.at("scope"))
      cells += row("Script", locale.at("script"))
      cells += row("Right to left", locale.at("rtl", default: false))
      cells += row("Coverage (%)", locale.at("completeness_pct", default: none))
      cells += row("Source declared", locale.at("source_path"))
    }
  } else if slug == "product-platform-config" {
    for (name, platform) in (("iOS", record.at("ios", default: none)), ("Android", record.at("android", default: none)), ("Web", record.at("web", default: none))) {
      if platform == none { continue }
      cells += group(name)
      cells += row("Splash color", platform.at("splash_color", default: none))
      cells += row("Adaptive icons declared", platform.at("adaptive_icons", default: none))
      cells += row("URL scheme declared", platform.at("url_scheme", default: none))
      cells += row("Deep link count", platform.at("deep_links"))
      cells += row("Universal link count", platform.at("universal_links"))
    }
  }
  cells
}

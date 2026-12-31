// Private evidence appendix. Registered operating records and selected links
// are available only when the data-room profile includes this section.
#import "../theme.typ": *
#import "registers.typ": register-cells

// Keep integer coefficients exact, including fractional scales and zero.
#let decimal-value(coefficient, places) = {
  let digits = str(calc.abs(coefficient))
  let sign = if coefficient < 0 { "−" } else { "" }
  if places == 0 { return sign + digits }
  digits = "0" * calc.max(0, places + 1 - digits.len()) + digits
  sign + digits.slice(0, digits.len() - places) + "." + digits.slice(digits.len() - places)
}

#let amount(value) = {
  if value == none { return none }
  let scale = value.at("scale")
  if "minor" in value {
    decimal-value(value.at("minor"), scale) + " " + value.at("currency")
  } else {
    let unit = value.at("unit")
    let n = decimal-value(value.at("units"), scale)
    if unit == "percentage" { return n + "%" }
    if unit == "currency" { return n }
    n + " " + unit
  }
}

#let percent(bps) = decimal-value(bps, 2) + "%"

#let reading(value) = if value == none { "Unavailable" } else { str(value) }

#let group(label) = (
  table.cell(colspan: 2, fill: rgb(color-ghost),
    text(size: 8.5pt, weight: 600, fill: rgb(color-ink), label)),
)

#let row(label, value) = {
  if value == none or value == () { return () }
  let display = if type(value) == array { value.join(", ") }
    else if type(value) == bool { if value { "Yes" } else { "No" } }
    else if label in ("Calculation", "Leave type", "Action", "Kind", "Disposition") { str(value).replace("_", " ") }
    else { str(value) }
  (
    text(size: 8pt, weight: 500, fill: rgb(color-graphite), label),
    text(size: 8.5pt, fill: rgb(color-ink), display),
  )
}

// Each record has an explicit presentation. Omitted fields stay out of the
// table, while zero, false and unavailable readings retain their meaning.
#let detail(slug, record) = {
  let cells = row("Entity", record.at("entity", default: none))
  if slug == "manifest" {
    cells += row("Repository created", record.at("created"))
    cells += row("Operating model", record.at("operating_model"))
  }
  else if slug == "brand-foundation" {
    cells += row("Colors", record.at("colors_ref", default: none))
    cells += row("Typography", record.at("typography_ref", default: none))
    cells += row("Logo", record.at("logo_ref", default: none))
    cells += row("Iconography", record.at("iconography_ref", default: none))
    cells += row("Writing guidance", record.at("voice_ref", default: none))
  }
  else if slug == "option-plan" {
    cells += row("Effective from", record.at("effective_from"))
    cells += row("Pool policy decision", record.at("pool_decision"))
  }
  else if slug == "jurisdiction-de" {
    let register = record.at("handelsregister")
    cells += row("First registration", register.at("first_registration", default: none))
    cells += row("Incorporation filing", register.at("incorporation_filing"))
  }
  else if slug == "consolidation" {
    cells += row("Reporting parent", record.at("parent"))
    for member in record.at("members") {
      cells += row("Included entity", member.at("entity"))
      cells += row("Inclusion date", member.at("inclusion_date"))
      cells += row("Direct interest at inclusion", member.at("direct_ownership"))
    }
  }
  else if slug == "legal-action-item" {
    cells += row("Owner", record.at("owner", default: none))
    cells += row("Due", record.at("due_date", default: none))
    cells += row("Current status", record.at("status"))
    cells += row("Filing", record.at("filing", default: none))
    for action in record.at("depends_on", default: ()) {
      cells += row("Prerequisite", action)
    }
  }
  else if slug == "tax-profile" {
    for schedule in record.at("contribution_schedules") {
      cells += group("Employer reference schedule")
      cells += row("Employer", schedule.at("employer"))
      cells += row("Jurisdiction", schedule.at("jurisdiction"))
      cells += row("Assessment currency", schedule.at("assessment_currency"))
      cells += row("Effective year", schedule.at("effective_year"))
      for rule in schedule.at("rules") {
        cells += row("Contribution rule", rule)
      }
    }
  }
  else if slug == "statutory-contribution" {
    cells += row("Rule code", record.at("kind"))
    cells += row("Jurisdiction", record.at("jurisdiction"))
    cells += row("Subdivision", record.at("subdivision"))
    cells += row("Assessment currency", record.at("assessment_currency"))
    cells += row("Effective year", record.at("effective_year"))
  }
  else if slug == "market-sizing" {
    cells += row("As of", record.at("as_of", default: none))
    for profile in record.at("icps") {
      cells += row("Customer profile", profile)
    }
  }
  else if slug == "gtm-strategy" {
    cells += row("As of", record.at("as_of", default: none))
    cells += row("Market estimate", record.at("market_sizing", default: none))
    for profile in record.at("competitive_landscape", default: ()) {
      cells += row("Market participant", profile)
    }
  }
  else if slug == "cohort" {
    cells += row("Product", record.at("product", default: none))
    cells += row("Acquisition date", record.at("period"))
    cells += row("Cohort size", record.at("size"))
    cells += row("Retention decimals (fraction)", record.at("retention_decimals", default: none))
  }
  else if slug == "financial-model" {
    let period = record.at("period")
    cells += row("Period start", period.at("start"))
    cells += row("Period end", period.at("end", default: none))
    for line in record.at("revenue_breakdown") {
      cells += group(line.at("stream"))
      cells += row("Revenue", amount(line.at("amount")))
    }
  }
  else if slug == "company-model" {
    cells += row("Reviewed", record.at("as_of", default: none))
    for plan in record.at("pillars") {
      cells += group(upper(plan.at("pillar")) + "  /  " + plan.at("mode").replace("_", " "))
      cells += row("Rationale", plan.at("rationale"))
      cells += row("Owner", plan.at("owner", default: none))
      cells += row("Provider", plan.at("provider", default: none))
      for rule in plan.at("requirements", default: ()) {
        cells += row("Minimum records", str(rule.at("minimum")) + " × " + rule.at("schema"))
        cells += row("Entity scope", rule.at("entity", default: none))
        cells += row("Required fields", rule.at("fields", default: ()))
      }
    }
  }
  else if slug == "ownership-link" {
    cells += row("Holder", record.at("holder", default: none))
    cells += row("Economic interest", percent(record.at("economic_bps")))
    cells += row("Voting interest", percent(record.at("voting_bps")))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Through", record.at("effective_through", default: none))
    cells += row("Basis", record.at("basis", default: none))
  }
  else if slug == "workforce-entry" {
    cells += group("Starts by hiring route")
    cells += row("Requisition", record.at("requisition"))
    cells += row("Direct hire", record.at("direct"))
    cells += group("Mandatory onboarding tasks")
    cells += row("Reviewed through", record.at("through", default: none))
    cells += row("Completed", str(record.at("completed")) + " of " + str(record.at("required")))
    cells += row("Completed late", record.at("completed_late"))
  }
  else if slug == "work-assignment" {
    cells += row("Person", record.at("person", default: none))
    cells += row("Role", record.at("role", default: none))
    cells += row("Manager", record.at("manager", default: none))
    cells += row("Allocation", percent(record.at("allocation_bps")))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Through", record.at("effective_through", default: none))
  }
  else if slug == "leave-policy" {
    cells += row("Leave type", record.at("leave_type", default: none))
    cells += row("Minutes per year", record.at("annual_minutes", default: none))
    cells += row("Paid share", percent(record.at("paid_bps")))
    cells += row("Approval required", record.at("approval_required", default: none))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Through", record.at("effective_through", default: none))
  }
  else if slug == "payroll-batch" {
    cells += row("Status", record.at("status", default: none))
    cells += row("Period start", record.at("period_start", default: none))
    cells += row("Period end", record.at("period_end", default: none))
    cells += row("Pay date", record.at("pay_date", default: none))
    cells += row("Recipients", record.at("recipient_count", default: none))
    cells += row("Gross", amount(record.at("gross", default: none)))
    cells += row("Deductions", amount(record.at("deductions", default: none)))
    cells += row("Net", amount(record.at("net", default: none)))
    cells += row("Employer contributions", amount(record.at("employer_contributions", default: none)))
    cells += row("Employer cost", amount(record.at("employer_cost", default: none)))
    cells += row("Approval", record.at("approval", default: none))
  }
  else if slug == "delegation" {
    cells += row("Grantor", record.at("grantor", default: none))
    cells += row("Delegate", record.at("delegate", default: none))
    cells += row("Action", record.at("action", default: none))
    cells += row("Limit", amount(record.at("limit", default: none)))
    cells += row("Account", record.at("account", default: none))
    cells += row("Obligation", record.at("obligation", default: none))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Through", record.at("effective_through", default: none))
    cells += row("Revoked", record.at("revoked_on", default: none))
  }
  else if slug == "approval-decision" {
    cells += row("Subject", record.at("subject", default: none))
    cells += row("Authority", record.at("delegation", default: none))
    cells += row("Requested by", record.at("requested_by", default: none))
    cells += row("Decided by", record.at("decided_by", default: none))
    cells += row("Decision date", record.at("decided_on", default: none))
    cells += row("Outcome", record.at("outcome", default: none))
    cells += row("Amount", amount(record.at("amount", default: none)))
  }
  else if slug == "agreement-obligation" {
    cells += row("Agreement", record.at("agreement", default: none))
    cells += row("Owner", record.at("owner", default: none))
    cells += row("Requirement", record.at("requirement", default: none))
    cells += row("Status", record.at("status", default: none))
    cells += row("Spending limit", amount(record.at("spending_limit", default: none)))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Due", record.at("due_on", default: none))
    cells += row("Closed", record.at("closed_on", default: none))
    cells += row("Evidence", record.at("evidence", default: none))
  }
  else if slug == "cash-account" {
    cells += row("Name", record.at("name", default: none))
    cells += row("Currency", record.at("currency", default: none))
    cells += row("Decimal places", record.at("scale", default: none))
    cells += row("Registry", record.at("registry", default: none))
    cells += row("Account key", record.at("account_key", default: none))
    cells += row("Opened", record.at("opened", default: none))
    cells += row("Closed", record.at("closed", default: none))
  }
  else if slug == "settlement" {
    cells += row("Account", record.at("account", default: none))
    cells += row("Value date", record.at("value_date", default: none))
    cells += row("Direction", record.at("direction", default: none))
    cells += row("Amount", amount(record.at("amount", default: none)))
    cells += row("Statement reference", record.at("statement_reference", default: none))
    cells += row("Approval", record.at("approval", default: none))
    cells += row("Obligation", record.at("obligation", default: none))
    cells += row("Bank transaction", record.at("bank_transaction", default: none))
  }
  else if slug == "location" {
    cells += row("Name", record.at("name", default: none))
    cells += row("Kind", record.at("kind", default: none))
    cells += row("Owner", record.at("owner", default: none))
    cells += row("Parent", record.at("parent", default: none))
    let address = record.at("address", default: none)
    if address != none {
      cells += row("Address", (
        address.at("street", default: none), address.at("city", default: none),
        address.at("state", default: none), address.at("postal_code", default: none),
        address.at("country"),
      ).filter(v => v != none))
    }
  }
  else if slug == "item-revision" {
    cells += row("Name", record.at("name", default: none))
    cells += row("Product", record.at("product", default: none))
    cells += row("Kind", record.at("kind", default: none))
    cells += row("SKU", record.at("sku", default: none))
    cells += row("Revision", record.at("revision", default: none))
    cells += row("Unit", record.at("unit", default: none))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Through", record.at("effective_to", default: none))
    for part in record.at("components", default: ()) {
      cells += row("Input per started unit", amount(part.at("quantity")) + " · " + part.at("item"))
    }
  }
  else if slug == "offer" {
    cells += row("Revision", record.at("item", default: none))
    cells += row("Side", record.at("side", default: none))
    cells += row("Channel", record.at("channel", default: none))
    cells += row("Net unit price", amount(record.at("unit_price", default: none)))
    cells += row("Minimum", amount(record.at("minimum", default: none)))
    cells += row("Price plan", record.at("plan", default: none))
    cells += row("Valid from", record.at("valid_from", default: none))
    cells += row("Through", record.at("valid_to", default: none))
  }
  else if slug == "trade-order" {
    cells += row("Counterparty", record.at("party", default: none))
    cells += row("Side", record.at("side", default: none))
    cells += row("Status", record.at("status", default: none))
    cells += row("Ordered", record.at("ordered_on", default: none))
    cells += row("Due", record.at("due_on", default: none))
    cells += row("Net subtotal", amount(record.at("net", default: none)))
    cells += row("Invoice", record.at("invoice", default: none))
    for item in record.at("lines") {
      cells += row("Line · " + item.at("line"), item.at("offer") + " · " +
        amount(item.at("quantity")) + " · " + amount(item.at("net")))
    }
  }
  else if slug == "execution" {
    cells += row("Kind", record.at("kind", default: none))
    cells += row("Revision", record.at("item", default: none))
    cells += row("Location", record.at("location", default: none))
    cells += row("Operator", record.at("operator", default: none))
    cells += row("Order", record.at("order", default: none))
    cells += row("Line", record.at("line", default: none))
    cells += row("Procedure", record.at("procedure", default: none))
    cells += row("Started", record.at("started_on", default: none))
    cells += row("Completed", record.at("completed_on", default: none))
    cells += row("Accepted", amount(record.at("accepted", default: none)))
    cells += row("Of which recovered", amount(record.at("recovered", default: none)))
    cells += row("Rejected", amount(record.at("rejected", default: none)))
    cells += row("Evidence", record.at("evidence", default: none))
  }
  else if slug == "service-series" {
    cells += row("Product", record.at("product"))
    cells += row("Resource", record.at("location"))
    cells += row("Booked", record.at("booked_on"))
    cells += row("Capacity per session", record.at("capacity"))
    cells += row("Visits per place", record.at("sessions_per_place"))
    let limits = record.at("limits", default: none)
    if limits != none {
      cells += row("Price plan", limits.at("plan"))
      cells += row("Capacity rule", limits.at("capacity_dimension"))
      cells += row("Visit rule", limits.at("sessions_dimension"))
    }
    for booking in record.at("bookings") {
      cells += row("Billed customer", booking.at("customer"))
      cells += row("Invoice", booking.at("invoice") + " · line " + str(booking.at("line")))
      cells += row("Execution", booking.at("execution", default: none))
    }
    for slot in record.at("sessions", default: ()) {
      cells += group("Session " + str(slot.at("key")) + "  ·  Scheduled " + slot.at("scheduled_on"))
      cells += row("Replaces session", slot.at("replaces", default: none))
      cells += row("Time", slot.at("starts_at") + " – " + slot.at("ends_at"))
      cells += row("Operator", slot.at("operator"))
      let cancellation = slot.at("cancellation", default: none)
      let delivery = slot.at("delivery", default: none)
      if cancellation != none {
        cells += row("Cancelled", cancellation.at("cancelled_on"))
        cells += row("Incident", cancellation.at("incident", default: none))
        cells += row("Evidence", cancellation.at("evidence"))
      }
      if delivery != none {
        cells += row("Attendance", str(delivery.at("attended")) + " attended of " +
          str(delivery.at("register").len()) + " booked · recorded " + delivery.at("recorded_on"))
        cells += row("Evidence", delivery.at("evidence"))
      }
      if delivery == none and cancellation == none {
        cells += row("Outcome", "No outcome in this selection")
      }
    }
  }
  else if slug == "stock-movement" {
    cells += row("Date", record.at("date", default: none))
    cells += row("Sequence", record.at("sequence", default: none))
    cells += row("Kind", record.at("kind", default: none))
    cells += row("Revision", record.at("item", default: none))
    cells += row("Lot", record.at("lot", default: none))
    cells += row("Quantity", amount(record.at("quantity", default: none)))
    cells += row("From", record.at("from", default: none))
    cells += row("To", record.at("to", default: none))
    cells += row("Execution", record.at("execution", default: none))
    cells += row("Evidence", record.at("evidence", default: none))
  }
  else if slug == "customer-return" {
    cells += row("Customer", record.at("customer"))
    cells += row("Sales order", record.at("order"))
    cells += row("Original shipment", record.at("shipment"))
    cells += row("Revision", record.at("item"))
    cells += row("Lot", record.at("lot"))
    cells += row("Return location", record.at("location"))
    cells += row("Opened", record.at("opened_on"))
    cells += row("Owner", record.at("owner"))
    cells += row("Authorization", record.at("authorization"))
    cells += row("Authorized quantity", amount(record.at("quantity")))
    cells += row("Reason", record.at("reason"))
    for event in record.at("events", default: ()) {
      cells += group("Custody · " + event.at("date") + " · #" + str(event.at("sequence")))
      let action = event.at("kind")
      cells += row("Disposition", if action == "receive" { "Received on hold" }
        else if action == "release" { "Returned to usable stock" } else { "Written off" })
      cells += row("Quantity", amount(event.at("quantity")))
      cells += row("Operator", event.at("operator"))
      cells += row("Evidence", event.at("evidence"))
    }
    cells += row("Handling closed", record.at("closed_on", default: none))
    let claim = record.at("claim", default: none)
    if claim != none {
      cells += group("Customer request · settlement unverified")
      cells += row("Requested", claim.at("requested_on"))
      cells += row("Remedy", claim.at("kind"))
      cells += row("Net amount requested", amount(claim.at("amount", default: none)))
      cells += row("Request evidence", claim.at("evidence"))
    }
  }
  else if slug == "integration-binding" {
    cells += row("Integration", record.at("integration", default: none))
    cells += row("Direction", record.at("direction", default: none))
    cells += row("Account alias", record.at("account", default: none))
    cells += row("Dataset", record.at("dataset", default: none))
    cells += row("Key fields", record.at("key_fields", default: none))
    cells += row("Local record type", record.at("target_schema", default: none))
    cells += row("Owner", record.at("owner", default: none))
  }
  else if slug == "subscription" {
    cells += row("Customer", record.at("customer"))
    cells += row("Product", record.at("product"))
    cells += row("Agreement", record.at("contract"))
    cells += row("Activity metric", record.at("activity_metric", default: none))
    for change in record.at("events") {
      cells += group("Service decision")
      cells += row("Action", change.at("action"))
      cells += row("Effective", change.at("effective_on"))
      cells += row("Recorded", change.at("recorded_on"))
      cells += row("Decision evidence", change.at("evidence"))
      cells += row("Trial ends before", change.at("trial_until", default: none))
      let terms = change.at("terms", default: none)
      if terms != none {
        cells += row("Plan", terms.at("plan"))
        cells += row("Rate basis", terms.at("basis"))
        cells += row("Units", terms.at("units"))
        cells += row("Price per unit", amount(terms.at("unit_price")))
        cells += row("Renewal boundary", terms.at("renew_on"))
      }
    }
    for period in record.at("periods", default: ()) {
      cells += group("Service interval")
      cells += row("Start", period.at("start"))
      cells += row("End", period.at("end"))
      cells += row("Recorded", period.at("recorded_on"))
      cells += row("Observation", period.at("observation", default: none))
      cells += row("Issued invoice", period.at("invoice", default: none))
      cells += row("Line number", period.at("invoice_line", default: none))
      cells += row("Recognition schedule", period.at("recognition", default: none))
    }
  }
  else if slug == "integration-run" {
    cells += row("Binding", record.at("binding", default: none))
    cells += row("Run key", record.at("run_key", default: none))
    cells += row("Started", record.at("started_on", default: none))
    cells += row("Finished", record.at("finished_on", default: none))
    cells += row("Outcome", record.at("outcome", default: none))
    cells += row("Rows", record.at("rows", default: none))
    cells += row("Rejected rows", record.at("rejected", default: none))
    cells += row("Accepted records", record.at("records", default: none))
  }
  else if slug == "metric-observation" {
    cells += row("Metric", record.at("metric", default: none))
    cells += row("Start", record.at("start", default: none))
    cells += row("End", record.at("end", default: none))
    cells += row("Recorded", record.at("recorded_on", default: none))
    cells += row("Reading", amount(record.at("value", default: none)))
    cells += row("Currency", record.at("currency", default: none))
    cells += row("Calculation", record.at("calculation", default: none))
    cells += row("Evidence", record.at("evidence", default: none))
    for dimension in record.at("dimensions", default: ()) {
      cells += row("Dimension", dimension.at("name") + " · " + dimension.at("value"))
    }
  }
  else if slug == "metric-snapshot" {
    cells += row("Month", record.at("period", default: none))
    cells += row("Date", record.at("date", default: none))
    cells += row("Through", record.at("as_of", default: none))
    cells += row("Recorded", record.at("recorded_at", default: none))
    cells += row("Metric", record.at("metric", default: none))
    cells += row("Reading", record.at("value", default: none))
    cells += row("Source", record.at("source", default: none))
    cells += row("Basis", record.at("basis", default: none))
    cells += row("Provenance", record.at("provenance", default: none))
    cells += row("Provenance note", record.at("provenance_note", default: none))
    cells += row("Note", record.at("note", default: none))
    cells += row("Restated", record.at("restated_on", default: none))
    cells += row("Restatement reason", record.at("restated_reason", default: none))
    for sample in record.at("values", default: ()) {
      cells += row(sample.at("metric"), reading(sample.at("value")))
      cells += row("Unit", sample.at("unit", default: none))
      cells += row("Note", sample.at("note", default: none))
    }
  }
  else if slug == "brand-use" {
    cells += row("Asset", record.at("asset", default: none))
    cells += row("Revision", record.at("revision", default: none))
    cells += row("Purpose", record.at("purpose", default: none))
    cells += row("Medium", record.at("medium", default: none))
    cells += row("Territories", record.at("territories", default: none))
    cells += row("Catalogue", record.at("catalog", default: none))
    cells += row("Brand", record.at("brand", default: none))
    cells += row("Campaign", record.at("campaign", default: none))
    cells += row("Rights", record.at("rights_record", default: none))
    cells += row("Approved by", record.at("approved_by", default: none))
    cells += row("Approved", record.at("approved_on", default: none))
    cells += row("Valid from", record.at("valid_from", default: none))
    cells += row("Through", record.at("valid_until", default: none))
    cells += row("Withdrawn", record.at("withdrawn_on", default: none))
    cells += row("Evidence", record.at("evidence", default: none))
  }
  else if slug == "publication-outlet" {
    cells += row("Name", record.at("name", default: none))
    cells += row("Medium", record.at("medium", default: none))
    cells += row("Platform", record.at("platform", default: none))
    cells += row("Channel", record.at("channel", default: none))
    cells += row("Territories", record.at("territories", default: none))
    cells += row("Opened", record.at("opened_on", default: none))
    cells += row("Closed", record.at("closed_on", default: none))
  }
  else if slug == "publication" {
    cells += row("Title", record.at("title", default: none))
    cells += row("Format", record.at("format", default: none))
    cells += row("Outlet", record.at("outlet", default: none))
    cells += row("Scheduled", record.at("scheduled_for", default: none))
    cells += row("Published", record.at("published_on", default: none))
    cells += row("Withdrawn", record.at("withdrawn_on", default: none))
    cells += row("Brand permissions", record.at("brand_uses", default: none))
    cells += row("Work", record.at("work", default: none))
    cells += row("Contributors", record.at("contributors", default: none))
    cells += row("Sponsorship", record.at("sponsorship", default: none))
    cells += row("Revenue stream", record.at("revenue_stream", default: none))
    cells += row("Invoice", record.at("invoice", default: none))
    for observation in record.at("measurements", default: ()) {
      cells += group(observation.at("name") + "  /  " + observation.at("period_start") +
        " to " + observation.at("period_end"))
      cells += row("Measurement", amount(observation.at("value")))
      cells += row("Definition", observation.at("definition", default: none))
      cells += row("Evidence", observation.at("evidence"))
    }
  }
  else if slug == "knowledge-term" {
    cells += row("Term", record.at("term", default: none))
    cells += row("Definition", record.at("definition", default: none))
    cells += row("Aliases", record.at("aliases", default: none))
    cells += row("Context", record.at("context", default: none))
    cells += row("Language", record.at("language", default: none))
    cells += row("Maintainer", record.at("maintained_by", default: none))
    cells += row("Sources", record.at("sources", default: none))
    cells += row("Effective from", record.at("effective_from", default: none))
    cells += row("Review due", record.at("review_due", default: none))
    cells += row("Retired", record.at("retired_on", default: none))
  }
  else if slug == "retention-action" {
    cells += row("Asset", record.at("asset", default: none))
    cells += row("Batch", record.at("batch", default: none))
    cells += row("Schedule", record.at("schedule", default: none))
    cells += row("Triggered", record.at("triggered_on", default: none))
    cells += row("Due", record.at("due_on", default: none))
    cells += row("Processing record", record.at("processing_record", default: none))
    cells += row("Consent", record.at("consent", default: none))
    for hold in record.at("holds", default: ()) {
      cells += group("Hold placed " + hold.at("placed_on"))
      cells += row("Reason", hold.at("reason"))
      cells += row("Evidence", hold.at("evidence"))
      cells += row("Released", hold.at("released_on", default: none))
      cells += row("Release evidence", hold.at("release_evidence", default: none))
    }
    let completion = record.at("completion", default: none)
    if completion != none {
      cells += group("Completed " + completion.at("completed_on"))
      cells += row("Disposition", completion.at("disposition"))
      cells += row("Performed by", completion.at("performed_by"))
      cells += row("Evidence", completion.at("evidence"))
    }
  }
  else if slug == "impact-observation" {
    cells += row("Indicator", record.at("indicator", default: none))
    cells += row("Owner", record.at("owner", default: none))
    cells += row("Boundary", record.at("boundary", default: none))
    cells += row("Method", record.at("method", default: none))
    cells += row("Period start", record.at("period_start", default: none))
    cells += row("Period end", record.at("period_end", default: none))
    cells += row("Baseline", record.at("baseline", default: none))
    cells += row("Observed", amount(record.at("value", default: none)))
    cells += row("Product", record.at("product", default: none))
    cells += row("Supplier", record.at("supplier", default: none))
    cells += row("Metric", record.at("metric", default: none))
    cells += row("Disclosure", record.at("disclosure", default: none))
    cells += row("Evidence", record.at("evidence", default: none))
    let target = record.at("target", default: none)
    if target != none {
      cells += row("Target", target.at("direction").replace("_", " ") + " · " + amount(target.at("value")) +
        " by " + target.at("due_on"))
    }
  }
  else {
    cells += register-cells(slug, record, row, group)
  }
  cells
}

#let kinds = (
    ("manifest", "Operating model reference"),
    ("company-model", "Company scope"),
    ("jurisdiction-de", "German register entry"),
    ("consolidation", "Direct interests at inclusion"),
    ("board", "Board appointments"),
    ("ownership-link", "Ownership"),
    ("option-plan", "Option pool policy"),
    ("work-assignment", "Work assignments"),
    ("workforce-entry", "Workforce entry by employer"),
    ("leave-policy", "Leave policies"),
    ("payroll-batch", "Payroll batches"),
    ("delegation", "Delegated authority"),
    ("approval-decision", "Approval decisions"),
    ("agreement-obligation", "Agreement obligations"),
    ("control", "Recorded compliance status"),
    ("privacy-classification", "Privacy classification"),
    ("legal-action-item", "Legal action links"),
    ("tax-profile", "Contribution reference schedules"),
    ("statutory-contribution", "Regional contribution rules"),
    ("cash-account", "Cash accounts"),
    ("bank-account", "Bank account registers"),
    ("cash-position", "Reported cash positions"),
    ("settlement", "Settlements"),
    ("financial-model", "Revenue by stream"),
    ("market-sizing", "Market sizing inputs"),
    ("gtm-strategy", "Go-to-market references"),
    ("cohort", "Acquisition cohorts"),
    ("product-lifecycle", "Product milestones"),
    ("product-feature-flags", "Product feature settings"),
    ("product-aso", "Store listing copy"),
    ("product-localization", "Language coverage"),
    ("product-platform-config", "Platform configuration"),
    ("location", "Locations"),
    ("item-revision", "Item revisions"),
    ("offer", "Offers"),
    ("trade-order", "Trade orders"),
    ("execution", "Completed work"),
    ("service-series", "Service sessions"),
    ("stock-movement", "Stock movements"),
    ("customer-return", "Customer returns"),
    ("integration", "Connector configuration summary"),
    ("integration-binding", "Integration bindings"),
    ("subscription", "Recurring service decisions and intervals"),
    ("integration-run", "Integration receipts"),
    ("metric-observation", "Scoped measurements"),
    ("metric-snapshot", "Company snapshots"),
    ("brand-foundation", "Brand references"),
    ("brand-voice", "Voice guidance"),
    ("brand-asset-catalog", "Brand asset catalog"),
    ("brand-iconography", "Iconography"),
    ("brand-photography", "Photography guidelines"),
    ("brand-use", "Brand permissions"),
    ("publication-outlet", "Publication outlets"),
    ("publication", "Publications"),
    ("sponsorship", "Sponsorship agreements"),
    ("video", "Public video snapshots"),
    ("knowledge-term", "Defined terms"),
    ("retention-action", "Retention actions"),
    ("impact-observation", "Impact measurements"),
)

#let render-operating-records() = {
  let records = data.at("operating_records", default: (:))
  if records.len() == 0 { return }
  pagebreak(weak: true)
  section-heading("Operating records")
  let total = records.values().map(group => group.len()).sum()
  let count-label(n, label) = str(n) + " " + label + if n == 1 { "" } else { "s" }
  text(size: 9pt, weight: 600, fill: rgb(color-graphite),
    "INTERNAL   /   " + count-label(total, "record") + "   /   " + count-label(records.len(), "record type"))
  if data.at("report_config").at("period", default: none) != none {
    par(text(size: 8.5pt, fill: rgb(color-graphite),
      "Events and complete measurement periods are selected by date. Active registers show current details."))
  }
  for (key, title) in kinds {
    let entries = records.at(key, default: ())
    if entries.len() == 0 { continue }
    subsection-heading(title + "  ·  " + str(entries.len()))
    for record in entries {
      let identifier = if key == "manifest" { "manifest.yaml" } else { record.at("id", default: none) }
      if identifier == none {
        identifier = record.at("metric") + " · " + record.at("date")
      }
      let card = table(
        columns: (28%, 72%),
        inset: (x: 7pt, y: 3.5pt),
        stroke: (left: none, right: none, top: none, bottom: 0.4pt + rgb(color-mist)),
        table.header(
          table.cell(colspan: 2, fill: rgb(color-ink), inset: (x: 7pt, y: 5pt),
            text(font: font-mono, size: 8pt, weight: 600, fill: white, identifier)),
        ),
        ..detail(key, record),
      )
      // Keep a short record together. Long registers repeat the record ID on each page.
      layout(size => {
        let height = measure(card, width: size.width).height
        if height < 420pt { block(breakable: false, width: 100%, card) }
        else { card }
      })
    }
  }
}

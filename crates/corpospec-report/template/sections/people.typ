// People & Organization section
#import "../theme.typ": *

#let render-people() = {
  let people = data.at("people", default: (:))
  let team = people.at("team", default: ())
  let roles = people.at("roles", default: ())
  let org = people.at("org_structure", default: none)

  section-heading("People & Organization")

  // Org structure overview
  if org != none {
    anchor(org.at("id", default: "org"))
    text(size: 10pt, weight: 600, org.at("name", default: ""))
    h(8pt)
    text(size: 9pt, fill: rgb(color-graphite), org.at("type", default: ""))
    if org.at("entity", default: none) != none {
      h(8pt)
      pathref(str(org.at("entity", default: "")))
    }
    v(8pt)

    let units = org.at("units", default: ())
    if units.len() > 0 {
      for unit in units {
        block(
          width: 100%,
          inset: 10pt,
          radius: 4pt,
          stroke: 0.5pt + rgb(color-mist),
          below: 8pt,
          {
            text(size: 10pt, weight: 600, fill: rgb(color-ink), unit.at("name", default: ""))
            h(8pt)
            text(size: 8pt, fill: rgb(color-graphite), upper(unit.at("type", default: "")))
            if unit.at("site", default: none) != none {
              h(8pt)
              text(size: 8pt, fill: rgb(color-graphite), unit.at("site", default: ""))
            }
            if unit.at("head", default: none) != none {
              linebreak()
              text(size: 9pt, fill: rgb(color-graphite), "Head: ")
              pathref(str(unit.at("head", default: "")))
            }
            let members = unit.at("members", default: ())
            if members.len() > 0 {
              linebreak()
              text(size: 9pt, fill: rgb(color-graphite), "Members: ")
              for (j, m) in members.enumerate() {
                if j > 0 { text(size: 9pt, ", ") }
                pathref(str(m))
              }
            }
            if unit.at("headcount", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), "Headcount: " + str(unit.at("headcount", default: 0)))
            }
            let planned = unit.at("planned_roles", default: ())
            if planned.len() > 0 {
              linebreak()
              text(size: 9pt, fill: rgb(color-graphite), "Planned Roles: ")
              for (j, r) in planned.enumerate() {
                if j > 0 { text(size: 9pt, ", ") }
                pathref(str(r))
              }
            }
          }
        )
      }
    }
  }

  // Team members
  if team.len() > 0 {
    v(8pt)
    subsection-heading("Team")

    for person in team {
      anchor(person.at("id", default: ""))

      block(
        width: 100%,
        inset: 12pt,
        radius: 4pt,
        stroke: 0.5pt + rgb(color-mist),
        below: 8pt,
        {
          // Header row
          grid(
            columns: (1fr, auto),
            {
              let name = person.at("name", default: (:))
              text(size: 12pt, weight: 600, name.at("full", default: ""))
              if name.at("given", default: none) != none or name.at("family", default: none) != none {
                h(8pt)
                text(size: 9pt, fill: rgb(color-graphite),
                  "(" + name.at("given", default: "") + " " + name.at("family", default: "") + ")")
              }
              if person.at("type", default: none) != none {
                h(8pt)
                text(size: 8pt, fill: rgb(color-graphite), person.at("type", default: ""))
              }
            },
            status-badge(person.at("status", default: "")),
          )

          v(4pt)

          // Contact
          if person.at("email", default: none) != none {
            text(size: 9pt, fill: rgb(color-graphite), "Email: ")
            text(size: 9pt, person.at("email", default: ""))
            h(16pt)
          }
          if person.at("phone", default: none) != none {
            text(size: 9pt, fill: rgb(color-graphite), "Phone: ")
            text(size: 9pt, str(person.at("phone", default: "")))
            h(16pt)
          }

          // Role — linked
          if person.at("role", default: none) != none {
            text(size: 9pt, fill: rgb(color-graphite), "Role: ")
            pathref(str(person.at("role", default: "")))
            h(16pt)
          }

          // Unit
          if person.at("unit", default: none) != none {
            text(size: 9pt, fill: rgb(color-graphite), "Unit: ")
            text(size: 9pt, str(person.at("unit", default: "")))
          }

          // Legal employer — first-class PathRef. Often distinct from
          // `unit`, which names the organisational group within the employer.
          if person.at("employer", default: none) != none {
            if person.at("unit", default: none) != none { h(16pt) }
            text(size: 9pt, fill: rgb(color-graphite), "Employer: ")
            pathref(str(person.at("employer", default: "")))
          }

          v(2pt)

          // Dates
          let parts = ()
          if person.at("start_date", default: none) != none {
            parts.push("Start: " + str(person.at("start_date", default: "")))
          }
          if person.at("end_date", default: none) != none {
            parts.push("End: " + str(person.at("end_date", default: "")))
          }
          if parts.len() > 0 {
            text(size: 8pt, fill: rgb(color-graphite), parts.join(" | "))
            v(2pt)
          }

          // Date of birth
          if person.at("date_of_birth", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), "DOB: " + str(person.at("date_of_birth", default: "")))
            v(2pt)
          }

          // Personal address
          let paddr = person.at("personal_address", default: none)
          if paddr != none {
            let addr-parts = ()
            if paddr.at("street", default: none) != none { addr-parts.push(str(paddr.at("street", default: ""))) }
            if paddr.at("city", default: none) != none { addr-parts.push(str(paddr.at("city", default: ""))) }
            if paddr.at("state", default: none) != none { addr-parts.push(str(paddr.at("state", default: ""))) }
            if paddr.at("postal_code", default: none) != none { addr-parts.push(str(paddr.at("postal_code", default: ""))) }
            addr-parts.push(paddr.at("country", default: ""))
            text(size: 8pt, fill: rgb(color-graphite), "Address: " + addr-parts.join(", "))
            v(2pt)
          }

          // Equity — linked
          if person.at("equity", default: none) != none {
            text(size: 8pt, fill: rgb(color-graphite), "Equity: ")
            pathref(str(person.at("equity", default: "")))
            v(2pt)
          }

          // Bio
          if person.at("bio", default: none) != none {
            v(4pt)
            text(size: 9pt, fill: rgb(color-steel), person.at("bio", default: ""))
          }
        }
      )
    }
  }

  // Roles
  if roles.len() > 0 {
    v(12pt)
    subsection-heading("Role Definitions")

    for role in roles {
      anchor(role.at("id", default: ""))

      block(
        width: 100%,
        inset: 10pt,
        radius: 4pt,
        fill: rgb(color-ghost),
        below: 8pt,
        {
          // Header row
          grid(
            columns: (1fr, auto),
            {
              text(size: 11pt, weight: 600, role.at("title", default: ""))
              if role.at("abbreviation", default: none) != none {
                h(6pt)
                text(size: 9pt, fill: rgb(color-graphite), "(" + role.at("abbreviation", default: "") + ")")
              }
            },
            text(size: 8pt, fill: rgb(color-graphite), upper(role.at("level", default: ""))),
          )

          v(4pt)

          // Metadata
          grid(
            columns: (auto, auto, auto),
            column-gutter: 16pt,
            {
              text(size: 8pt, fill: rgb(color-graphite), "Unit: ")
              text(size: 9pt, role.at("unit", default: ""))
            },
            if role.at("reports_to", default: none) != none {
              text(size: 8pt, fill: rgb(color-graphite), "Reports to: ")
              pathref(str(role.at("reports_to", default: "")))
            },
            {
              text(size: 8pt, fill: rgb(color-graphite), "Headcount: ")
              text(size: 9pt, str(role.at("headcount", default: "--")))
            },
          )

          // Responsibilities
          let resp = role.at("responsibilities", default: ())
          if resp.len() > 0 {
            v(4pt)
            for r in resp {
              text(size: 9pt, fill: rgb(color-steel), sym.bullet + " ")
              text(size: 9pt, str(r))
              linebreak()
            }
          }

          // Compensation
          let comp = role.at("compensation_band", default: none)
          if comp != none {
            v(4pt)
            text(size: 8pt, fill: rgb(color-graphite), "Compensation: ")
            let comp-min = float(comp.at("min", default: 0))
            let comp-max = float(comp.at("max", default: 0))
            let comp-cur = comp.at("currency", default: entity-currency)
            if comp-min == comp-max {
              text(size: 9pt, fmt-currency(comp-min, currency: comp-cur))
            } else {
              text(size: 9pt,
                fmt-currency(comp-min, currency: comp-cur)
                + " \u{2013} "
                + fmt-currency(comp-max, currency: comp-cur)
              )
            }
            if comp.at("equity_percentage", default: none) != none {
              text(size: 9pt, " + " + str(comp.at("equity_percentage", default: "")) + " equity")
            }
            if comp.at("note", default: none) != none {
              linebreak()
              text(size: 8pt, fill: rgb(color-graphite), str(comp.at("note", default: "")))
            }
          }
        }
      )
    }
  }
}

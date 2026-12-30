#import "../theme.typ": *
#import "../statement.typ": *

#let render-financial-highlights() = {
  section-heading("Financial Highlights")
  if latest != none {
    statement-chart(latest)
  } else {
    posting-summary()
    for m in primary-statements {
      statement-chart(m)
    }
  }
}

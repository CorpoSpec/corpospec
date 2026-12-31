# Read the private field register

A coverage percentage answers whether the model has a field. It says little
about the evidence in a particular checkout or what will be printed.

```sh
corpospec report register . --corpospec-dir examples/acme \
  --schema incident --check --html incident.html
corpospec-report register . --corpospec-dir examples/acme \
  --pillar operations --fields
corpospec-report generate . --corpospec-dir examples/acme \
  --profile data-room --sections field-register -o operations-review.pdf
```

Look for `corrective_actions.completed`. The two completed actions are in
**one** incident document. Both are counted. The register summarizes
affected customers as 12 and retains the range of completion dates. It
does not include the text of the root cause or the names or identifiers of
the people responsible. A completed flag does not establish that the fix
worked.

## Choose a scope

The command summarizes the current checkout across dates and entities.
Use an appropriate dated report when checking a cutoff. The report
excludes local documents outside the public registry. Use
`corpospec report fields . --sources` separately to inspect private
filenames, exact keys and extensions.

- `--schema` selects a published type and expands the field list.
  `--pillar` selects a whole pillar. Use `root` for the manifest.
- `--include-unused` adds types absent from the company. `--fields`
  includes presence-only, withheld and unpopulated fields in text output.
  JSON and HTML include every rule in scope.
- `--check` requires at least one valid registered document in scope.
  Invalid records or policy drift fail regardless of this flag. No check
  requires every optional field to be present.
- The HTML file can search types, canonical paths and approved summary
  labels. Filter by pillar and treatment. Printing expands the current
  selection and retains the original scope totals.
- The dedicated PDF always covers all populated types. Select
  `field-register` alone in the data-room profile, without a period.
  Each entry shows its available summaries and the number of fields
  in each category. The complete decisions are in the command output.
  The dedicated template input contains only the reduced report, tool
  version, generation timestamp and section configuration.

The new HTML and dedicated PDF require unused destination filenames.
Treat the outputs as private. Even a total of one whistleblower report
or an absence of people records can be sensitive. A field's presence can
sometimes be inferred from related data or schema requirements. Other
reports, the source viewer and the ordinary data room have different
disclosure rules and can include identifiable records.

## Interpret the decisions

The [decision table](src/register/fields.tsv) covers all 4,824 canonical
paths across 198 record types in this development version.

| Rule | Paths | Output |
| --- | ---: | --- |
| Choices | 455 | Counts for explicitly enumerated labels |
| Flags | 94 | Counts of true and false, including false |
| Days | 385 | Earliest and latest supplied local calendar days |
| Range | 130 | Minimum and maximum of selected nonmonetary measures |
| Presence | 2,709 | Documents containing data, without the data itself |
| Withhold | 1,051 | No individual count or value |

The register withholds incorporation filing and direct ownership references
and all survey fields. The metric calculation choice may still signal that
a company measures response rates. A metric’s numeric reading is presence-only.

A status distribution counts declarations, including historical rows in
lists. The two endpoints of a range can come from different documents.
Ranges do not add unlike units or establish relationships between fields.
Dates preserve the written calendar day and offset context is discarded.
Numeric ranges use finite values within the safe integer bounds of a
double. Monetary, cross-currency and exact quantity comparisons belong in
the accounting and operating reports.

A remote job posting can contain extra keys that belong only to a postal
address. Those keys do not count as evidence for field presence, pillar
requirements or lifecycle tests. The original source stays intact for
inspection and verification. Open extensions are outside this review.

## Maintain the policy

Each tab-separated line names a schema, a rule and one or more
space-separated canonical paths. A choices rule names one path and a
fourth column lists the approved literals. Add each new canonical field
once. The 317 typed paths under `custom` are withheld as a group for each
applicable schema. The `custom.*` rule cannot promote an extension to a
summary or presence count. Keep private data withheld. A new string value must never be copied
into a summary solely because it matches the expected type.

The test suite checks the complete set of paths, duplicate decisions,
the literal lists (including constraints beside a schema reference), both
command adapters, output permissions and the data received by a custom
template. The example matrix compares byte-identical PDFs from both
commands for the four standard profiles and the separate field register.
With `pdftotext` available, the suite also checks rendered values and
the absence of source markers. The older static template scan is a
supplementary regression test for selected sections. It cannot certify
that every field value appears in a PDF.

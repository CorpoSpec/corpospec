"""Small schema probes for the public field usage audit."""
from collections import Counter
import unittest

from check_companies import isolation_types
from check_field_usage import REVIEWED, REVIEWED_SITES, Walk, review


def counts(schema, docs, fields):
    return Walk(schema, docs).counts("fixture", {"records": len(docs), "fields": fields}, docs)


class Isolation(unittest.TestCase):
    def test_only_a_distinct_possible_neighbour_in_the_same_company_counts(self):
        active = {"a": "alone", "b": "incoming", "c": "missing", "d": "same",
                  "e": "related", "f": "related", "g": "connected"}
        graph = {k: set() for k in active}
        graph["f"].add("g")
        graph["g"].add("f")
        declared = {("entity", "alone"), ("alone", "role"), ("person", "alone"),
                    ("manifest", "alone"), ("company-model", "alone"), ("related", "incoming"),
                    ("missing", "absent"), ("same", "same"), ("related", "related"),
                    ("connected", "related")}
        self.assertEqual(isolation_types(active, graph, declared), {
            "no_relation": {"alone": 1},
            "counterpart_absent": {"missing": 1, "same": 1},
            "counterpart_present": {"incoming": 1, "related": 1},
        })


class FieldUsage(unittest.TestCase):
    def test_empty_zero_false_and_omission_are_distinct(self):
        schema = {
            "required": ["hires", "fee", "active"],
            "properties": {"hires": {"items": {}}, "fee": {}, "active": {}, "note": {}},
        }
        got = counts(schema, [{"hires": [], "fee": 0, "active": False}],
                     {"hires": 0, "fee": 1, "active": 1, "note": 0})
        self.assertEqual(got["unused_required_explicit_empty"], 1)
        self.assertEqual(got["unused_optional_omitted_in_active_owner"], 1)
        self.assertEqual(got["unused"], 2)

    def test_required_children_need_an_applicable_parent_or_list_item(self):
        item = {"type": "object", "required": ["value"], "properties": {"value": {}}}
        nullable = {"anyOf": [item, {"type": "null"}]}
        schema = {"required": ["parent", "rows", "nullable", "nonempty"], "properties": {
            "parent": nullable,
            "rows": {"type": "array", "items": item},
            "nullable": {"type": ["array", "null"], "minItems": 1, "items": item},
            "nonempty": {"type": "array", "minItems": 1, "items": item},
        }}
        docs = [{"parent": None, "rows": [], "nullable": None, "nonempty": [{"value": 0}]}]
        got = counts(schema, docs, {"parent": 0, "parent.value": 0, "rows.value": 0,
                                    "nullable.value": 0, "nonempty.value": 1})
        self.assertEqual(got["paths_required"], 2)
        self.assertEqual(got["unused_required_explicit_empty"], 1)
        self.assertEqual(got["unused_conditional_no_active_owner"], 3)

    def test_discriminator_beside_reference_selects_only_its_branch(self):
        schema = {
            "$defs": {"Place": {"properties": {"name": {}}, "required": ["name"]}},
            "oneOf": [
                {"$ref": "#/$defs/Place", "properties": {"kind": {"const": "office"}},
                 "required": ["kind"]},
                {"properties": {"kind": {"const": "remote"}}, "required": ["kind"]},
            ],
        }
        got = counts(schema, [{"kind": "remote"}], {"kind": 1, "name": 0})
        self.assertEqual(got["unused_conditional_no_active_owner"], 1)
        self.assertEqual(got["unused_object_arms"], 1)
        self.assertEqual(got["unused_literals"], 1)
        with self.assertRaisesRegex(ValueError, "unmatched"):
            Walk(schema, [{"kind": "office"}])

    def test_unknown_and_ambiguous_values_never_choose_an_arm_by_order(self):
        schema = {"anyOf": [{"required": ["customer"]}, {"required": ["vendor"]}]}
        for value in [{}, {"customer": 1, "vendor": 1}]:
            with self.assertRaisesRegex(ValueError, "Ambiguous or unmatched"):
                Walk(schema, [value])

    def test_a_variant_swap_requires_review_even_at_the_same_total(self):
        sites = {}
        for path, (names, total) in REVIEWED_SITES.items():
            selected = names.split()
            sites[path] = {**dict.fromkeys(selected, True),
                           **{f"absent{i}": False for i in range(total - len(selected))}}
        review(Counter(REVIEWED), sites)
        sites["sponsorship.sponsor"] = {"entity_ref": True, "external": False}
        with self.assertRaisesRegex(ValueError, "sponsorship.sponsor"):
            review(Counter(REVIEWED), sites)


if __name__ == "__main__":
    unittest.main()

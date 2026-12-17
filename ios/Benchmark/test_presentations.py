import unittest
from presentations import measure, rows


class Presentations(unittest.TestCase):
    def test_reference(self):
        xml = """<trace-query-result><node><schema><col><mnemonic>swap-id</mnemonic></col></schema>
        <row><num id="1" fmt="0x1a">26</num></row><row><num ref="1"/></row>
        </node></trace-query-result>"""
        self.assertEqual(list(rows(xml)), [{"swap-id": "26"}] * 2)

    def test_only_app_swaps_inside_phase(self):
        # Swap 2 has two updates. Swap 3 belongs to a different process.
        updates = [{"swap-id": i, "process": p} for i, p in
                   [(1, "app"), (2, "app"), (2, "app"), (3, "other"), (4, "app"), (5, "app")]]
        swaps = [{"swap-id": i, "timestamp": i * 1000000} for i in range(1, 6)]
        hitches = [{"start": 2000000, "process": "app", "duration": 900000},
                   {"start": 3000000, "process": "other", "duration": 100000},
                   {"start": 5000000, "process": "app", "duration": 500000}]
        self.assertEqual(measure("app", 2000000, 5000000, updates, swaps, hitches),
                         ([2000000, 4000000], [0.9]))
        self.assertEqual(measure("app", 0, 1000000, updates, swaps, hitches), ([], []))


if __name__ == "__main__":
    unittest.main()

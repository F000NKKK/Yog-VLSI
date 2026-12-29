import unittest

from registration_trace import constructor_export_order


def export(name, frame):
    address = f"yog-vlsi:{name}"
    return [
        f"provide\t{address}\t",
        f"call\tyog:bus/declare\t{frame}",
        f"descriptor\tyog:bus/declare\t{address}",
    ]


PREFIX = ["on\ttick\t0", "on\tsaving\t0", "content\tyog:content/register\titem:example"]
SUFFIX = ["provide\tyog:storage/read/yog-vlsi\t", "on\tstarted\t0"]


class RegistrationTraceTest(unittest.TestCase):
    def test_only_unique_constructor_export_order_is_ignored(self):
        old = PREFIX + export("a", "00") + export("b", "11") + SUFFIX
        new = PREFIX + export("b", "11") + export("a", "00") + SUFFIX
        self.assertNotEqual(old, new)
        self.assertEqual(constructor_export_order(old), constructor_export_order(new))

    def test_changed_lifecycle_or_frame_still_fails_comparison(self):
        original = PREFIX + export("a", "00") + export("b", "11") + SUFFIX
        changed = [PREFIX[1], PREFIX[0], PREFIX[2]] + export("a", "00") + export("b", "11") + SUFFIX
        changed_frame = PREFIX + export("a", "ff") + export("b", "11") + SUFFIX
        self.assertNotEqual(constructor_export_order(original), constructor_export_order(changed))
        self.assertNotEqual(constructor_export_order(original), constructor_export_order(changed_frame))

    def test_duplicate_provider_and_mismatched_descriptor_are_rejected(self):
        duplicate = PREFIX + export("a", "00") + export("a", "11") + SUFFIX
        malformed = PREFIX + export("a", "00") + export("b", "11") + SUFFIX
        malformed[5] = "descriptor\tyog:bus/declare\tyog-vlsi:wrong"
        for trace in (duplicate, malformed):
            with self.assertRaises(AssertionError):
                constructor_export_order(trace)


if __name__ == "__main__":
    unittest.main()

import tempfile
import unittest
from pathlib import Path
from public_bridge_input import LANE_PINS, digest, manifest, prepare


class PublicBridgeInputTests(unittest.TestCase):
    def test_lane_pins_are_distinct_and_fixed(self):
        self.assertEqual({lane: digest(manifest(lane)) for lane in LANE_PINS}, LANE_PINS)
        self.assertNotEqual(manifest("windows-installed"), manifest("windows-portable"))

    def test_unknown_lane_refused(self):
        with self.assertRaises(ValueError):
            manifest("untrusted")

    def test_wrong_archive_never_creates_staging_directory(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            archive = base / "wrong.zip"
            archive.write_bytes(b"not a valid release")
            output = base / "bridge"
            with self.assertRaises(ValueError):
                prepare(archive, output)
            self.assertFalse(output.exists())


if __name__ == "__main__":
    unittest.main()

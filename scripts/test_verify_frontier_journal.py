"""Independent controls for the Frontier journal on-disk evidence decoder."""

import struct
import unittest
import zlib

from verify_frontier_journal import decode_slot, district_ledgers


def encoded_slot(generation, world, ledgers, seed=41):
    data = (b"NOEMAEX1" + struct.pack("<QIHHHBB", seed, generation,
                                     70, 55, 33, generation, world)
            + b"".join(sum(1 << (n - 1) for n in ledger).to_bytes(384, "little")
                       for ledger in ledgers))
    return data + struct.pack("<I", zlib.crc32(data))


class FrontierJournalValidatorTests(unittest.TestCase):
    def test_independent_decoder_recovers_exact_saved_ledgers(self):
        ledgers = [[1, 70], [3, 42], []]
        counts, restored = decode_slot(encoded_slot(1, 1, ledgers), 1, 1)
        self.assertEqual(counts, [70, 55, 33])
        self.assertEqual(district_ledgers(restored), ledgers)

    def test_wrong_identity_or_world_is_rejected(self):
        for record in (encoded_slot(1, 1, [[], [], []], seed=42),
                       encoded_slot(1, 2, [[], [], []])):
            with self.assertRaisesRegex(ValueError, "header"):
                decode_slot(record, 1, 1)

    def test_corrupt_crc_and_out_of_range_bit_rejected(self):
        good = encoded_slot(1, 1, [[1], [2], []])
        bad = good[:-1] + bytes([good[-1] ^ 1])
        with self.assertRaisesRegex(ValueError, "Corrupt"):
            decode_slot(bad, 1, 1)
        with self.assertRaisesRegex(ValueError, "Out-of-range"):
            decode_slot(encoded_slot(1, 1, [[71], [2], []]), 1, 1)

    def test_missing_or_cross_world_discoveries_rejected(self):
        for ledger in ([[], [1], []], [[1], [1], [1]], [[1, 1], [1], []]):
            with self.assertRaises(ValueError):
                district_ledgers(ledger)


if __name__ == "__main__":
    unittest.main()

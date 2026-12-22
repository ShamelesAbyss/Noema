"""Independent controls for the Frontier journal on-disk evidence decoder."""

import struct
import unittest
import zlib

from verify_frontier_journal import decode_slot, district_ledgers


def encoded_slot(sequence, world, ledgers, seed=41, generation=1):
    data = (b"NOEMAEX1" + struct.pack("<QIHHHBB", seed, generation,
                                     70, 55, 33, sequence, world)
            + b"".join(sum(1 << (n - 1) for n in ledger).to_bytes(384, "little")
                       for ledger in ledgers))
    return data + struct.pack("<I", zlib.crc32(data))


class FrontierJournalValidatorTests(unittest.TestCase):
    def test_independent_decoder_recovers_exact_saved_ledgers(self):
        ledgers = [[1, 70], [3, 42], []]
        maxima, restored = decode_slot(encoded_slot(1, 1, ledgers), 1, 1)
        self.assertEqual(maxima, [70, 55, 33])
        self.assertEqual(district_ledgers(restored), ledgers)

    def test_sparse_anchor_ids_remain_exact_and_are_not_dense_indices(self):
        # Only three visited IDs in both worlds. In each world the largest
        # actual ID is greater than the whole visited-ledger cardinality.
        authored = [[2, 31, 70], [4, 7, 55], []]
        maxima, decoded = decode_slot(encoded_slot(1, 1, authored), 1, 1)
        self.assertEqual(maxima, [70, 55, 33])
        self.assertEqual(district_ledgers(decoded), authored)
        self.assertNotIn(3, decoded[0])

    def test_initial_slot_has_sequence_zero_but_generation_one(self):
        empty = [[], [], []]
        saved = [[2, 70], [3, 55], []]
        self.assertEqual(decode_slot(encoded_slot(0, 0, empty), 0, 0), ([70, 55, 33], empty))
        self.assertEqual(decode_slot(encoded_slot(1, 1, saved), 1, 1), ([70, 55, 33], saved))
        with self.assertRaisesRegex(ValueError, "header"):
            decode_slot(encoded_slot(0, 0, empty, generation=0), 0, 0)
        with self.assertRaisesRegex(ValueError, "sequence"):
            decode_slot(encoded_slot(1, 0, empty), 0, 0)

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

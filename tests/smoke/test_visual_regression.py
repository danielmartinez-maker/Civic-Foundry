"""Unit contracts for GFX-08 deterministic screenshot comparison."""

from __future__ import annotations

import io
import pathlib
import tempfile
import unittest

from PIL import Image

from isometric_visual_smoke import assert_visual_change, assert_visual_match, visual_difference


def make_png(size=(4, 4), color=(40, 50, 60), edits=()):
    image = Image.new("RGB", size, color)
    for x, y, rgb in edits:
        image.putpixel((x, y), rgb)
    output = io.BytesIO()
    image.save(output, format="PNG")
    return output.getvalue()


class VisualRegressionTests(unittest.TestCase):
    def test_identical_images_have_no_changed_pixels_or_bounds(self):
        frame = make_png()
        result = visual_difference(frame, frame)
        self.assertEqual(result["changed_pixels"], 0)
        self.assertEqual(result["changed_fraction"], 0)
        self.assertEqual(result["mean_channel_error"], 0)
        self.assertIsNone(result["bounds"])

    def test_small_channel_noise_is_ignored_but_mean_error_is_recorded(self):
        base = make_png()
        near = make_png(edits=((1, 1, (48, 50, 60)),))
        result = visual_difference(base, near, channel_tolerance=8)
        self.assertEqual(result["changed_pixels"], 0)
        self.assertGreater(result["mean_channel_error"], 0)

    def test_localized_visual_change_reports_fraction_and_bounding_box(self):
        base = make_png()
        changed = make_png(edits=((1, 2, (255, 50, 60)),))
        result = visual_difference(base, changed, channel_tolerance=8)
        self.assertEqual(result["changed_pixels"], 1)
        self.assertAlmostEqual(result["changed_fraction"], 1 / 16)
        self.assertEqual(result["bounds"], (1, 2, 2, 3))

    def test_dimension_mismatch_is_rejected(self):
        with self.assertRaisesRegex(ValueError, "dimensions"):
            visual_difference(make_png(), make_png(size=(5, 4)))

    def test_invalid_channel_tolerance_is_rejected(self):
        for threshold in (-1, 256, 1.5):
            with self.subTest(threshold=threshold), self.assertRaises(ValueError):
                visual_difference(make_png(), make_png(), channel_tolerance=threshold)

    def test_match_rejects_large_regression_with_diff_artifact(self):
        with tempfile.TemporaryDirectory() as folder:
            with self.assertRaisesRegex(AssertionError, "visual regression"):
                assert_visual_match(
                    make_png(), make_png(color=(240, 20, 20)),
                    name="sample.png", output_dir=pathlib.Path(folder),
                    max_changed_fraction=0.01, max_mean_error=0.1,
                )
            self.assertTrue((pathlib.Path(folder) / "sample-diff.png").is_file())

    def test_match_allows_small_bounded_noise(self):
        assert_visual_match(
            make_png(), make_png(edits=((2, 2, (44, 50, 60)),)),
            name="noise.png", max_changed_fraction=0, max_mean_error=0.2,
        )

    def test_change_rejects_identical_frames_and_accepts_real_change(self):
        with self.assertRaisesRegex(AssertionError, "visually unchanged"):
            assert_visual_change(make_png(), make_png(), name="overlay", min_changed_fraction=0.01)
        assert_visual_change(
            make_png(), make_png(edits=((2, 2, (255, 0, 0)),)),
            name="overlay", min_changed_fraction=0.05,
        )


if __name__ == "__main__":
    unittest.main()

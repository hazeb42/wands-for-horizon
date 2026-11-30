#!/usr/bin/env python3
"""Les textures des cinq baguettes : python3 tools/test_textures.py (il faut Pillow, `python3-pil`)."""
import itertools
import pathlib
import unittest

from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parent.parent
TEXTURES = ROOT / "mod/assets/wands_for_horizon/textures/item"
NAMES = [f"{tier}_wand" for tier in ("stone", "iron", "diamond", "netherite", "unbreakable")]
SIZE = 32


def load(name: str) -> Image.Image:
    with Image.open(TEXTURES / f"{name}.png") as image:
        image.load()
        return image


class Textures(unittest.TestCase):
    def test_files_are_rgba_32x32(self):
        for name in NAMES:
            with self.subTest(name):
                self.assertTrue((TEXTURES / f"{name}.png").is_file(), f"{name}.png absent")
                image = load(name)
                self.assertEqual((image.mode, image.size), ("RGBA", (SIZE, SIZE)))

    def test_corners_are_transparent(self):
        for name in NAMES:
            with self.subTest(name):
                image = load(name).convert("RGBA")
                for corner in itertools.product((0, SIZE - 1), repeat=2):
                    self.assertEqual(image.getpixel(corner)[3], 0, f"coin {corner} opaque")

    def test_has_opaque_pixels(self):
        for name in NAMES:
            with self.subTest(name):
                alpha = load(name).convert("RGBA").getchannel("A")
                self.assertGreater(alpha.histogram()[255], 0)

    def test_no_two_textures_are_identical(self):
        pixels = {name: load(name).convert("RGBA").tobytes() for name in NAMES}
        for first, second in itertools.combinations(NAMES, 2):
            with self.subTest(f"{first} / {second}"):
                self.assertNotEqual(pixels[first], pixels[second])


if __name__ == "__main__":
    unittest.main()

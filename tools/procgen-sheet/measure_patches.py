#!/usr/bin/env python3
"""Measure patches of an image scaled to 1024x1024 (as street_compare.sh renders).

  measure_patches.py <image> name:w:h:x:y ...       median RGB and luminance per patch
  measure_patches.py --paving <image> w:h:x:y <walk w:h:x:y>
      cobble statistics: patch median / sidewalk median, share of pixels darker
      than 0.7 of the patch median (dark joints), darkest 10 % / median

Used for the light calibration and the cobble measurements of the street
comparison (referenzen/haeuser/vergleich). Needs ffmpeg.
"""
import subprocess, sys

def pixels(img, crop):
    w, h, x, y = crop.split(":")
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", img, "-vf",
        f"scale=1024:1024,crop={w}:{h}:{x}:{y},format=rgb24", "-f", "rawvideo", "-"],
        capture_output=True, check=True).stdout
    return sorted((0.2126 * raw[i] + 0.7152 * raw[i + 1] + 0.0722 * raw[i + 2], raw[i], raw[i + 1], raw[i + 2])
                  for i in range(0, len(raw), 3))

def main(a):
    if a[0] == "--paving":
        img, patch, walk = a[1:4]
        p, w = pixels(img, patch), pixels(img, walk)
        med, wmed = p[len(p) // 2][0], w[len(w) // 2][0]
        dark = sum(1 for v in p if v[0] < 0.7 * med) / len(p)
        print(f"cobbles/walk {med / wmed:.2f}  dark joints {100 * dark:.0f} %  p10/median {p[len(p) // 10][0] / med:.2f}")
        return
    img = a[0]
    for spec in a[1:]:
        name, crop = spec.split(":", 1)
        p = pixels(img, crop)
        m = p[len(p) // 2]
        print(f"{name:<14} {m[1]:3d} {m[2]:3d} {m[3]:3d}  L{m[0]:3.0f}")

if __name__ == "__main__":
    main(sys.argv[1:])

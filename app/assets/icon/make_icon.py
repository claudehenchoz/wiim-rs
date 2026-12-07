"""Draws the wiim-rs icon and writes the files the build uses.

The icon is the app's volume dial: a knob with its accent dot inside a ring of ticks, on an
ink tile. Colours are the design tokens (app/src/theme/tokens.rs). Small sizes get a
simpler drawing, because ticks turn to noise below about 48 px.

Run `python make_icon.py` in this folder (needs ImageMagick's `magick`). It writes:
  icon.svg      the full drawing, for reference
  icon.ico      16 to 256 px, embedded in wiim-rs.exe by app/build.rs
  icon-32.png   window icon on Windows (title bar)
  icon-256.png  window icon elsewhere, and the Linux desktop icon
  icon-1024.png the macOS icon: the same drawing with the margin macOS icons have
"""

import math
import pathlib
import subprocess
import tempfile

INK = "#1B1B1A"  # LIGHT.ink: the tile
EDGE = "#3A3A37"  # DARK.control: keeps the tile's shape on a dark taskbar
KNOB = "#ECEBE7"  # DARK.ink
LIT = "#C4C2BD"  # DARK.ink_2: ticks up to the volume
DIM = "#55534F"  # DARK.tick: ticks above it
ACCENT = "#E2571E"  # LIGHT.accent (on the light knob)

# The dial sweeps 270 degrees, open at the bottom; the volume shown is 62 %.
START, SWEEP, VOLUME = 135.0, 270.0, 0.62


def point(radius, degrees):
    a = math.radians(degrees)
    return 128 + radius * math.cos(a), 128 + radius * math.sin(a)


def svg(ticks, tick_width, knob, dot, dot_at):
    """One drawing on a 256 unit square. `ticks` is the number of ticks (0: none)."""
    out = [
        '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">',
        f'<rect x="2" y="2" width="252" height="252" rx="58" fill="{INK}" stroke="{EDGE}" stroke-width="4"/>',
    ]
    for i in range(ticks):
        part = i / (ticks - 1)
        (x1, y1), (x2, y2) = (point(r, START + SWEEP * part) for r in (86, 104))
        colour = LIT if part <= VOLUME + 1e-6 else DIM
        out.append(
            f'<line x1="{x1:.2f}" y1="{y1:.2f}" x2="{x2:.2f}" y2="{y2:.2f}" '
            f'stroke="{colour}" stroke-width="{tick_width}" stroke-linecap="round"/>'
        )
    out.append(f'<circle cx="128" cy="128" r="{knob}" fill="{KNOB}"/>')
    x, y = point(dot_at, START + SWEEP * VOLUME)
    out.append(f'<circle cx="{x:.2f}" cy="{y:.2f}" r="{dot}" fill="{ACCENT}"/>')
    out.append("</svg>")
    return "\n".join(out) + "\n"


FULL = svg(ticks=28, tick_width=5, knob=64, dot=9, dot_at=44)
MEDIUM = svg(ticks=16, tick_width=9, knob=62, dot=11, dot_at=40)
SMALL = svg(ticks=0, tick_width=0, knob=86, dot=19, dot_at=52)

# Which drawing each size uses.
SIZES = [(16, SMALL), (20, SMALL), (24, SMALL), (32, SMALL), (40, SMALL),
         (48, MEDIUM), (64, MEDIUM), (128, FULL), (256, FULL)]


def main():
    here = pathlib.Path(__file__).parent
    (here / "icon.svg").write_text(FULL, encoding="utf-8", newline="\n")
    with tempfile.TemporaryDirectory() as tmp:
        tmp = pathlib.Path(tmp)
        pngs = []
        for size, drawing in SIZES:
            source = tmp / f"{size}.svg"
            source.write_text(drawing, encoding="utf-8")
            png = tmp / f"{size}.png"
            # Render large, then scale down: cleaner edges than rendering small.
            subprocess.run(
                ["magick", "-background", "none", "-density", "384", str(source),
                 "-filter", "Lanczos", "-resize", f"{size}x{size}", "-strip", f"PNG32:{png}"],
                check=True,
            )
            pngs.append(png)
            if size in (32, 256):
                (here / f"icon-{size}.png").write_bytes(png.read_bytes())
        subprocess.run(["magick", *map(str, pngs), str(here / "icon.ico")], check=True)
        # macOS: the tile is 824 px on a 1024 px canvas (Apple's icon grid).
        source = tmp / "full.svg"
        source.write_text(FULL, encoding="utf-8")
        subprocess.run(
            ["magick", "-background", "none", "-density", "576", str(source),
             "-filter", "Lanczos", "-resize", "824x824", "-gravity", "center",
             "-extent", "1024x1024", "-strip", f"PNG32:{here / 'icon-1024.png'}"],
            check=True,
        )


if __name__ == "__main__":
    main()

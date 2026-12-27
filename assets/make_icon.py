"""Draw the RilsHub app icon (1024px PNG) — run: python3 assets/make_icon.py
A git graph on a deep gradient tile: two branches (two accounts, two colours)
leave one trunk and merge back."""
from PIL import Image, ImageDraw, ImageFilter
import sys

S = 4096  # supersample, scaled down to 1024 at the end
out = sys.argv[1] if len(sys.argv) > 1 else "assets/icon.png"

# macOS tile: 824px rounded square inside 1024 canvas, radius ~185
pad, rad = int(S * 100 / 1024), int(S * 185 / 1024)
box = (pad, pad, S - pad, S - pad)

# vertical gradient tile
grad = Image.new("RGB", (1, S))
top, bot = (49, 46, 129), (13, 148, 136)  # indigo-900 -> teal-600
for y in range(S):
    t = y / (S - 1)
    grad.putpixel((0, y), tuple(int(a + (b - a) * t) for a, b in zip(top, bot)))
grad = grad.resize((S, S))
mask = Image.new("L", (S, S), 0)
ImageDraw.Draw(mask).rounded_rectangle(box, rad, fill=255)

img = Image.new("RGBA", (S, S), (0, 0, 0, 0))
shadow = Image.new("RGBA", (S, S), (0, 0, 0, 0))
ImageDraw.Draw(shadow).rounded_rectangle((box[0], box[1] + 60, box[2], box[3] + 60), rad, fill=(0, 0, 0, 110))
img.alpha_composite(shadow.filter(ImageFilter.GaussianBlur(70)))
img.paste(grad, (0, 0), mask)

d = ImageDraw.Draw(img)
u = S / 1024
W = int(54 * u)  # line width
white = (255, 255, 255, 255)
amber, sky = (251, 191, 36, 255), (125, 211, 252, 255)

trunk_x = 512 * u
top_y, bot_y = 250 * u, 790 * u
d.line([(trunk_x, top_y), (trunk_x, bot_y)], fill=white, width=W)

def curve(p0, p1, p2, p3, color):
    # cubic bezier drawn as a chain of round dots: smooth joints, round caps
    n = 400
    for i in range(n + 1):
        t = i / n
        x = (1-t)**3*p0[0] + 3*(1-t)**2*t*p1[0] + 3*(1-t)*t**2*p2[0] + t**3*p3[0]
        y = (1-t)**3*p0[1] + 3*(1-t)**2*t*p1[1] + 3*(1-t)*t**2*p2[1] + t**3*p3[1]
        d.ellipse((x - W/2, y - W/2, x + W/2, y + W/2), fill=color)

def branch(x, color):
    cy = 525 * u
    curve((trunk_x, 730*u), (trunk_x, 620*u), (x, 660*u), (x, cy), color)
    curve((x, cy), (x, 390*u), (trunk_x, 430*u), (trunk_x, 320*u), color)
    r = 70 * u
    d.ellipse((x - r, cy - r, x + r, cy + r), fill=color)
    d.ellipse((x - r * 0.45, cy - r * 0.45, x + r * 0.45, cy + r * 0.45), fill=(30, 41, 99, 255))

branch(322 * u, amber)
branch(702 * u, sky)
d.line([(trunk_x, top_y), (trunk_x, bot_y)], fill=white, width=W)

# trunk commits
for y in (250, 790):
    r = 78 * u
    cy = y * u
    d.ellipse((trunk_x - r, cy - r, trunk_x + r, cy + r), fill=white)
    d.ellipse((trunk_x - r * 0.45, cy - r * 0.45, trunk_x + r * 0.45, cy + r * 0.45), fill=(30, 41, 99, 255))

img.resize((1024, 1024), Image.LANCZOS).save(out)
print(out)

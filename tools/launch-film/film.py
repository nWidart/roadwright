"""Cuts the takes into the launch film.

    python film.py picture --out FILE [--size 960x540] [--from S --to S] [--jobs 6]
    python film.py stills --at 0.5,3,14 --out FOLDER

All times are in seconds from the start of the film. `bar(n, beat)` turns a
place in the music into a time. See README.md for the whole build.
"""
import argparse
import json
import math
import subprocess
import tempfile
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path

import cv2
import numpy as np
import skia

HERE = Path(__file__).resolve().parent
WORK = HERE.parents[1] / "target/film"
TAKES = WORK / "takes"
FPS, W, H, SECONDS = 60, 1920, 1080, 60.0
BEAT = 0.55514
INK, SUN, PAPER = 0xFF101C38, 0xFFFFDA3F, 0xFFFFF9E9
CSS = 1.5  # A page pixel in the film, with the whole page in frame.


def bar(n, beat=0.0):
    return (4 * n + beat) * BEAT


# When each take starts in the film. The mix reads this too.
START = {
    "jam": 0.0, "noor-late": bar(2), "redraw": bar(3), "flow": bar(6), "bridge": bar(8), "bridge-used": bar(9, 2),
    "bus": bar(10), "lights": bar(12), "layers": bar(13), "memory": bar(14), "leaf": bar(16), "region": bar(18),
    "noor-on-time": bar(21), "before": bar(23), "after": bar(23),
}
SPLIT, END, LAST_HIT = bar(23), bar(24), 57.74
# Frames left out at the start of a take. The road tool lets go of its preview in these.
SKIP = {"flow": 3}


# --- Movement ---------------------------------------------------------------

def clamp(x, lo=0.0, hi=1.0):
    return max(lo, min(hi, x))


def ramp(t, a, b):
    return clamp((t - a) / (b - a))


def smooth(t, a, b):
    p = ramp(t, a, b)
    return p * p * p * (p * (6 * p - 15) + 10)


def out(t, a, b, power=3):
    return 1 - (1 - ramp(t, a, b)) ** power


def spring(t, start, seconds=0.42, bounce=0.18):
    """From 0 to 1, a little past it, then still."""
    x = (t - start) / seconds
    if x <= 0:
        return 0.0
    if x >= 1.6:
        return 1.0
    damp = -math.log(max(bounce, 1e-3)) / math.pi
    turn = math.pi * 1.25
    tail = 1 - ramp(x, 1.2, 1.6)
    return 1 - math.exp(-damp * turn * x * 1.6) * math.cos(turn * x) * tail


def lerp(a, b, p):
    if isinstance(a, (tuple, list)):
        return tuple(lerp(x, y, p) for x, y in zip(a, b))
    return a + (b - a) * p


# --- Footage ----------------------------------------------------------------

@lru_cache(None)
def log(name):
    return json.loads((TAKES / f"{name}.json").read_text())


def index(take, t):
    """The frame of a take that the film shows at a time."""
    return max(0, min(log(take)["frames"] - 1, round((t - START[take]) * FPS) + SKIP.get(take, 0)))


class Footage:
    """Reads a take forward, starting again only when asked to go back."""

    def __init__(self):
        self.open = {}

    def close(self):
        for process, _, _ in self.open.values():
            process.kill()
            process.wait()
        self.open.clear()

    def frame(self, name, index):
        process, at, image = self.open.get(name, (None, None, None))
        if at == index:
            return image
        if process is None or index < at or index > at + 90:
            if process:
                process.kill()
            process = subprocess.Popen(
                ["ffmpeg", "-v", "error", "-ss", f"{max(0, (index - 0.5) / FPS):.5f}", "-i", str(TAKES / f"{name}.mp4"),
                 "-vf", "scale=in_color_matrix=bt709:in_range=tv:out_range=pc,format=rgb24", "-f", "rawvideo", "-"],
                stdout=subprocess.PIPE)
            at = index - 1
        while at < index:
            data = process.stdout.read(2560 * 1440 * 3)
            if len(data) < 2560 * 1440 * 3:
                break
            image = np.frombuffer(data, np.uint8).reshape(1440, 2560, 3)
            at += 1
        self.open[name] = (process, index, image)
        return image


FOOTAGE = Footage()


WHOLE = ((640, 360), CSS)  # The whole page.


def inside(centre, scale):
    """The nearest centre that keeps the window on the page."""
    return clamp(centre[0], 960 / scale, 1280 - 960 / scale), clamp(centre[1], 540 / scale, 720 - 540 / scale)


def view(image, centre, scale):
    """A window on the page: what is at its centre, and film pixels per page pixel."""
    scale = max(scale, CSS)
    x, y = inside(centre, scale)
    if abs(scale - CSS) < 1e-6:
        return cv2.resize(image, (W, H), interpolation=cv2.INTER_AREA)
    k = scale / 2
    m = np.float32([[k, 0, 960 - x * scale], [0, k, 540 - y * scale]])
    return cv2.warpAffine(image, m, (W, H), flags=cv2.INTER_CUBIC if k > 0.9 else cv2.INTER_LINEAR, borderMode=cv2.BORDER_REPLICATE)


def shot(name, t, *, pose=None, punch=(0.0, 0.0), whip=None):
    """One frame of a take.

    `pose(t)` moves the window. `punch` sets how hard the shot pushes in over
    its first frames and its last ones, so two shots meet while both move.
    `whip` is when the shot ends.
    """
    image, start = FOOTAGE.frame(name, index(name, t)), START[name]

    def at(when):
        centre, scale = pose(when) if pose else WHOLE
        push = 1 + punch[0] * (1 - ramp(when, start, start + 0.2)) ** 3
        if whip:
            push += punch[1] * ramp(when, whip - 0.13, whip) ** 2.4
        return centre, scale * push

    centre, scale = at(t)
    after = at(t + 0.5 / FPS)[1] / at(t - 0.5 / FPS)[1]
    if abs(after - 1) > 0.006:
        # An open shutter over a fast push.
        steps = 5
        total = np.zeros((H, W, 3), np.float32)
        for i in range(steps):
            c, s = at(t + (i / (steps - 1) - 0.5) * 0.7 / FPS)
            total += view(image, c, s)
        return np.clip(total / steps + 0.5, 0, 255).astype(np.uint8)
    return view(image, centre, scale)


def on_film(point, centre, scale):
    x, y = inside(centre, scale)
    return 960 + (point[0] - x) * scale, 540 + (point[1] - y) * scale


# --- Drawing ----------------------------------------------------------------

@lru_cache(None)
def font(weight, size):
    face = skia.Typeface.MakeFromFile(str(WORK / f"fonts/Barlow-{weight}.ttf"))
    made = skia.Font(face, size)
    made.setSubpixel(True)
    made.setEdging(skia.Font.Edging.kAntiAlias)
    made.setHinting(skia.FontHinting.kNone)
    return made


@lru_cache(None)
def picture(name):
    return skia.Image.MakeFromEncoded(skia.Data.MakeFromFileName(str(TAKES / name)))


def paint(color, alpha=1.0, **kw):
    made = skia.Paint(AntiAlias=True, Color=color, **kw)
    made.setAlphaf(clamp(alpha))
    return made


SOFT = skia.ImageFilters.DropShadow(0, 7, 14, 14, skia.ColorSetARGB(95, 8, 19, 43))


def words(canvas, text, x, y, size, *, weight="SemiBold", color=INK, alpha=1.0):
    f = font(weight, size)
    canvas.drawString(text, x - f.measureText(text) * 0.5, y, f, paint(color, alpha))


class Line:
    """A caption on a road-sign plate."""

    def __init__(self, start, end, text, at=(960, 158), size=74, width=None):
        self.start, self.end, self.text, self.at, self.size, self.fixed = start, end, text, at, size, width

    def says(self, t):
        return self.text(t) if callable(self.text) else self.text

    def width(self, t):
        if self.fixed:
            return self.fixed
        return font("SemiBold", self.size).measureText(self.says(t)) + 92

    @property
    def height(self):
        return 190 if self.text is NAME else round(self.size * 1.62)


NAME = object()


@lru_cache(None)
def letters():
    """Left and right edges of the name inside its picture."""
    ink = np.flatnonzero(picture("name.png").toarray()[..., 3].max(axis=0) > 40)
    return int(ink[0]), int(ink[-1]) + 1


def wordmark(canvas, x, y, width, brush):
    """The name, with its letters centred on x."""
    image, (left, right) = picture("name.png"), letters()
    k = width / (right - left)
    # The letters sit a little above the middle of their picture.
    canvas.drawImageRect(image, skia.Rect.MakeXYWH(x - (left + right) / 2 * k, y - image.height() * k * 0.485, image.width() * k, image.height() * k),
                         skia.SamplingOptions(skia.FilterMode.kLinear, skia.MipmapMode.kLinear), brush)


def plate(canvas, box):
    x, y, w, h = box
    radius = 20
    canvas.drawRRect(skia.RRect.MakeRectXY(skia.Rect.MakeXYWH(x, y, w, h), radius, radius), paint(SUN, ImageFilter=SOFT))
    if w > 40:
        inner = skia.RRect.MakeRectXY(skia.Rect.MakeXYWH(x + 8, y + 8, w - 16, h - 16), radius - 7, radius - 7)
        canvas.drawRRect(inner, paint(INK, Style=skia.Paint.kStroke_Style, StrokeWidth=4))


def says(canvas, line, t, box, shift, alpha):
    x, y, w, h = box
    if line.text is NAME:
        wordmark(canvas, x + w / 2, y + h / 2 + shift * h, 640, paint(INK, alpha))
        return
    metrics = font("SemiBold", line.size).getMetrics()
    words(canvas, line.says(t), x + w / 2, y + h / 2 + metrics.fCapHeight / 2 + shift * h, line.size, alpha=alpha)


def captions(canvas, t, lines):
    """Draw the plate. When one line follows another it changes in place."""
    for i, line in enumerate(lines):
        before = lines[i - 1] if i else None
        after = lines[i + 1] if i + 1 < len(lines) else None
        joined = before and line.start - before.end < 0.02
        joins = after and after.start - line.end < 0.02
        closing = 0.17
        if not line.start <= t < line.end + (0 if joins else closing):
            continue
        w, h, at = line.width(t), line.height, line.at
        p = spring(t, line.start, 0.36, 0.12)
        if joined:
            w = lerp(before.width(line.start - 1e-3), w, p)
            h = lerp(before.height, h, p)
            at = lerp(before.at, at, smooth(t, line.start, line.start + 0.4))
        else:
            w *= p
        if not joins:
            w *= 1 - ramp(t, line.end, line.end + closing) ** 2
        if w < 6:
            return
        box = (at[0] - w / 2, at[1] - h / 2, w, h)
        plate(canvas, box)
        canvas.save()
        canvas.clipRect(skia.Rect.MakeXYWH(box[0] + 12, box[1] + 12, max(0, w - 24), h - 24), True)
        rise = out(t, line.start + (0.03 if joined else 0.05), line.start + 0.3, 4)
        if joined and t < line.start + 0.14:
            q = ramp(t, line.start, line.start + 0.14)
            says(canvas, before, line.start - 1e-3, box, -0.75 * q * q, 1 - q)
        gone = 0 if joins else ramp(t, line.end - 0.07, line.end + 0.06)
        says(canvas, line, min(t, line.end - 1e-3), box, 0.8 * (1 - rise) - 0.6 * gone * gone, ramp(t, line.start + 0.03, line.start + 0.16) * (1 - gone))
        canvas.restore()
        return


def rings(canvas, t, take, labels, pose=lambda t: WHOLE):
    """A ring where the player clicked, for each of these clicks in a take."""
    for cue in log(take)["cues"]:
        p = ramp(t, START[take] + cue["t"], START[take] + cue["t"] + 0.42)
        if cue["label"] not in labels or not 0 < p < 1:
            continue
        at = on_film(log(take)["pointer"][cue["frame"]], *pose(t))
        q = 1 - (1 - p) ** 3
        canvas.drawCircle(*at, 14 + 62 * q, paint(SUN, (1 - p) ** 1.4, Style=skia.Paint.kStroke_Style, StrokeWidth=9 * (1 - p) + 1))
        canvas.drawCircle(*at, 14 + 62 * q, paint(INK, 0.55 * (1 - p) ** 1.4, Style=skia.Paint.kStroke_Style, StrokeWidth=2))


def marker(canvas, t, start, boxes, pose, color=SUN):
    """Run a marker pen over words in a panel, under their ink."""
    centre, scale = pose
    done = 0.0
    total = sum(b[2] for b in boxes)
    p = smooth(t, start, start + 0.3) * total
    for x, y, w, h in boxes:
        part = clamp((p - done) / w) if w else 0
        done += w
        if part <= 0:
            continue
        a, b = on_film((x - 3, y - 1), centre, scale), on_film((x + w * part + 3, y + h + 1), centre, scale)
        canvas.drawRRect(skia.RRect.MakeRectXY(skia.Rect.MakeLTRB(*a, *b), 7, 7), paint(color, 1, BlendMode=skia.BlendMode.kMultiply))


HALF_WIPE = 0.18


def lane_wipe(old, new, t, cut):
    """A road sweeps across and leaves the next shot behind it."""
    p = ramp(t, cut - HALF_WIPE, cut + HALF_WIPE)
    p = p * p * (3 - 2 * p)
    wide, lean = 330, 300
    x = -wide - lean + p * (W + 2 * wide + 2 * lean)
    mask = np.zeros((H, W), np.uint8)
    cv2.fillPoly(mask, [np.int32([(-9999, 0), (x + lean, 0), (x - lean, H), (-9999, H)])], 255, cv2.LINE_AA)
    m = mask[..., None].astype(np.float32) / 255
    both = (old * (1 - m) + new * m).astype(np.uint8)

    def draw(canvas):
        def strip(a, b):
            path = skia.Path()
            path.addPoly([skia.Point(x + lean + a, -4), skia.Point(x + lean + b, -4), skia.Point(x - lean + b, H + 4), skia.Point(x - lean + a, H + 4)], True)
            return path
        canvas.drawPath(strip(-wide / 2 - 16, wide / 2 + 16), paint(INK))
        canvas.drawPath(strip(-wide / 2, wide / 2), paint(SUN))
        dash = skia.DashPathEffect.Make([120, 84], -t * 1700)
        canvas.drawLine(x + lean, -40, x - lean, H + 40, paint(INK, Style=skia.Paint.kStroke_Style, StrokeWidth=20, PathEffect=dash))
    return both, draw


def sign(canvas, at, size, arrow=1.0):
    """The mark: a yellow diamond with two roads that become one."""
    k = size / 64
    canvas.save()
    canvas.translate(at[0] - 32 * k, at[1] - 32 * k)
    canvas.scale(k, k)
    canvas.save()
    canvas.rotate(45, 32, 32)
    canvas.drawRRect(skia.RRect.MakeRectXY(skia.Rect.MakeXYWH(10, 10, 44, 44), 6, 6), paint(SUN))
    canvas.restore()
    if arrow > 0:
        pen = dict(Style=skia.Paint.kStroke_Style, StrokeWidth=8)
        for points in ([(20, 21), (32, 33), (32, 48)], [(44, 21), (32, 33), (32, 48)]):
            path = skia.Path()
            path.moveTo(*points[0])
            for q in points[1:]:
                path.lineTo(*q)
            length = skia.PathMeasure(path, False).getLength()
            canvas.drawPath(path, paint(INK, PathEffect=skia.DashPathEffect.Make([length * arrow + 1e-3, 999], 0) if arrow < 1 else None, **pen))
    canvas.restore()


def planted(canvas, t, start, foot, height=205):
    """The sign goes up on the island, on its own post."""
    p = spring(t, start, 0.44, 0.3)
    if p <= 0:
        return
    x, y = foot
    canvas.drawOval(skia.Rect.MakeXYWH(x - 54 * p, y - 11 * p, 108 * p, 22 * p), paint(INK, 0.28 * min(1, p)))
    top = y - height * p
    canvas.drawRRect(skia.RRect.MakeRectXY(skia.Rect.MakeLTRB(x - 7, top, x + 7, y), 5, 5), paint(0xFF5D6680))
    canvas.drawRect(skia.Rect.MakeLTRB(x - 7, top, x - 2, y - 3), paint(0xFF8B94AB))
    size = 206 * min(1.06, p)
    canvas.save()
    canvas.translate(x, top)
    canvas.rotate((1 - min(1, p)) * -14)
    k = size / 64
    canvas.save()
    canvas.rotate(45)
    edge = 25.4 * k
    canvas.drawRRect(skia.RRect.MakeRectXY(skia.Rect.MakeLTRB(-edge, -edge, edge, edge), 8 * k, 8 * k), paint(INK, ImageFilter=SOFT))
    canvas.restore()
    sign(canvas, (0, 0), size)
    canvas.restore()


# --- The film ---------------------------------------------------------------

def held(take, t):
    """Cars held up at the junction, as the town itself counts them."""
    return f"{log(take)['held'][index(take, t)]:.0f}"


def words_in(take, text):
    return log(take)["find"][text][-1]["box"]


BESIDE = (640, 178)  # Left of an open panel.
LINES = [
    Line(0.24, bar(1, -0.2), "Eleven people want to turn left.", at=(1296, 610), size=70),
    Line(bar(1, -0.2), bar(2, -0.1), lambda t: f"{held('jam', t)} cars held up."),
    Line(bar(2, 1.6), bar(3), "Noor was late for work.", at=BESIDE),
    Line(bar(3), bar(4, 2.6), "So redraw it."),
    Line(bar(6, 0.32), bar(7), NAME, at=(960, 170), width=760),
    Line(bar(7), bar(8, -0.35), lambda t: f"{held('redraw', bar(6))} cars held up. Now {held('flow', t)}."),
    Line(bar(8, 0.35), bar(8, 3.4), "Bend a road across the river."),
    Line(bar(8, 3.4), bar(9, 1.7), "Then bend it again."),
    Line(bar(10, 0.2), bar(10, 2.9), "Widen the street."),
    Line(bar(10, 2.9), bar(11, 3.6), "Give the bus its own lane."),
    Line(bar(12, 0.2), bar(13), "Hold the green a little longer.", at=(588, 158), size=70),
    Line(bar(13), bar(13, 1), "Queues.", size=92, width=560),
    Line(bar(13, 1), bar(13, 2), "Noise.", size=92, width=560),
    Line(bar(13, 2), bar(13, 3), "Air.", size=92, width=560),
    Line(bar(13, 3), bar(14, -0.3), "Freight.", size=92, width=560),
    Line(bar(14, 0.5), bar(15, 0.6), "Drivers remember the jams.", at=BESIDE, size=70),
    Line(bar(15, 0.6), bar(16, -0.35), "So they try another way.", at=BESIDE, size=70),
    Line(bar(16, 0.6), bar(17), "Need something bigger?"),
    Line(bar(18, 1.5), bar(19, 1.5), "5,663 people."),
    Line(bar(19, 1.5), bar(21, -0.4), "One road network."),
    Line(bar(21, 0.9), bar(22), "Noor, the next morning.", at=BESIDE),
    Line(bar(22), bar(23, -0.2), "On time.", at=BESIDE, size=92, width=560),
]


# The same place at the same time of day, before the edit and after it.
TWO_DAYS = [
    [Line(SPLIT + 0.1, SPLIT + 9, lambda t: f"Day 3: {held('before', t)} cars held up.", at=(464, 158), size=62)],
    [Line(SPLIT + BEAT, SPLIT + 9, lambda t: f"Day 4: {held('after', t)} cars held up.", at=(1456, 158), size=62)],
]


def two_days(t):
    """Two halves with a road between them. The road grows to fill the frame."""
    apart = 34 * (1 - out(t, SPLIT, SPLIT + 0.4, 4))
    base = np.zeros((H, W, 3), np.uint8)
    for side, take in enumerate(("before", "after")):
        half = cv2.resize(FOOTAGE.frame(take, index(take, t))[:, 640:1920], (W // 2, H), interpolation=cv2.INTER_AREA)
        slide = np.float32([[1, 0, apart * (1 - 2 * side)], [0, 1, 0]])
        base[:, side * W // 2:(side + 1) * W // 2] = cv2.warpAffine(half, slide, (W // 2, H), borderMode=cv2.BORDER_REPLICATE)

    def road(canvas):
        fill = ramp(t, END - 0.4, END) ** 2.4
        wide = lerp(74 * spring(t, SPLIT, 0.4, 0.2), W + 60, fill)
        canvas.drawRect(skia.Rect.MakeXYWH(W / 2 - wide / 2 - 8, -4, wide + 16, H + 8), paint(INK))
        canvas.drawRect(skia.Rect.MakeXYWH(W / 2 - wide / 2, -4, wide, H + 8), paint(SUN))
        dash = skia.DashPathEffect.Make([78, 56], (t - SPLIT) * 420)
        canvas.drawLine(W / 2, -10, W / 2, H + 10, paint(INK, 1 - ramp(t, END - 0.24, END - 0.06), Style=skia.Paint.kStroke_Style, StrokeWidth=12, PathEffect=dash))
    return base, [lambda c: [captions(c, t, lines) for lines in TWO_DAYS], road]


PANEL = ((943, 284), 1.9)


def panel_pose(start, leave=99, left=100):
    """Move in on an open panel, and back out again between two times."""
    def pose(t):
        p = smooth(t, start, start + 0.75) - smooth(t, leave, left)
        return lerp((640, 360), PANEL[0], p), CSS * (PANEL[1] / CSS) ** p
    return pose


# Cuts where a road wipes across, with the takes on both sides.
WIPES = [(bar(8), "flow", "bridge"), (bar(14), "layers", "memory"), (bar(16), "memory", "leaf")]


def frame(t):
    """The picture and what to draw over it at one moment."""
    over = []
    if t < bar(2):
        base = shot("jam", t, punch=(0, 0.3), whip=bar(2))
    elif t < bar(3):
        s = bar(2)
        pose = panel_pose(s + 0.62)
        base = shot("noor-late", t, pose=pose, punch=(0.22, 0.22), whip=bar(3))
        over.append(lambda c: rings(c, t, "noor-late", ["pick"], pose))
        over.append(lambda c: marker(c, t, s + 1.35, words_in("noor-late", "late. Missed the shift deadline."), pose(t)))
    elif t < bar(6):
        pose = lambda t: (lerp((640, 360), (650, 372), smooth(t, bar(4), bar(6))), CSS * 1.16 ** smooth(t, bar(4, 2), bar(6)))
        base = shot("redraw", t, pose=pose, punch=(0.18, 0))
        over.append(lambda c: rings(c, t, "redraw", ["home 1", "home 2"], pose))
    elif t < bar(8):
        s = bar(6)
        # Out from where the last shot ended, with a kick as the build lands.
        pose = lambda t: (lerp((650, 372), (640, 360), smooth(t, s, s + 0.9)),
                          CSS * 1.16 ** (1 - smooth(t, s, s + 0.9)) * (1 + 0.03 * (1 - ramp(t, s, s + 0.3)) ** 3))
        base = shot("flow", t, pose=pose)
        x, y = on_film(log("flow")["track"][index("flow", t)], *pose(t))
        over.append(lambda c: rings(c, t, "flow", ["build"], pose))
        over.append(lambda c: planted(c, t, s + 0.1, (x, y + 34)))
    elif t < bar(9, 2):
        base = shot("bridge", t)
        over.append(lambda c: rings(c, t, "bridge", ["built", "reshaped"]))
    elif t < bar(10):
        base = shot("bridge-used", t, punch=(0.12, 0.3), whip=bar(10))
    elif t < bar(12):
        base = shot("bus", t, punch=(0.2, 0.3), whip=bar(12))
        over.append(lambda c: rings(c, t, "bus", ["widen", "one way", "other way"]))
    elif t < bar(13):
        s = bar(12)
        pose = lambda t: (lerp((700, 330), (840, 262), smooth(t, s, s + 0.7)), lerp(1.6, 2.0, smooth(t, s, s + 0.7)) * (1 + 0.035 * (t - s)))
        base = shot("lights", t, pose=pose, punch=(0.2, 0))
        over.append(lambda c: rings(c, t, "lights", ["two more seconds"], pose))
    elif t < bar(14):
        # Each layer lands with a small push of its own.
        since = (t - bar(13)) % BEAT
        base = shot("layers", t, pose=lambda t: ((640, 360), CSS * (1 + 0.05 * (1 - ramp(since, 0, 0.22)) ** 3)))
    elif t < bar(16):
        s = bar(14)
        pose = panel_pose(s + 0.62, bar(15, 0.2), bar(15, 1.8))
        base = shot("memory", t, pose=pose)
        over.append(lambda c: rings(c, t, "memory", ["pick"], pose))
        over.append(lambda c: marker(c, t, s + 1.3, words_in("memory", "Worst hold-up remembered: 193 s."), pose(t)))
        over.append(lambda c: marker(c, t, s + 1.95, words_in("memory", "Trying a new way"), pose(t)))
    elif t < bar(18):
        base = shot("leaf", t)
        over.append(lambda c: rings(c, t, "leaf", ["set down", "build"]))
    elif t < bar(21):
        base = shot("region", t, punch=(0.06, 0.2), whip=bar(21))
    elif t < SPLIT:
        s = bar(21)
        pose = panel_pose(s + 1.0, bar(22, 1.1), bar(23))
        base = shot("noor-on-time", t, pose=pose, punch=(0.2, 0.25), whip=SPLIT)
        over.append(lambda c: rings(c, t, "noor-on-time", ["pick"], pose))
        good = log("noor-on-time")["find"]["on time."][-1]
        flips = s + good["frame"] / FPS
        if t >= flips:
            over.append(lambda c: marker(c, t, flips, good["box"], pose(t), 0xFF8FE3A8))
    else:
        base, over = two_days(t)
    for cut, old, new in WIPES:
        if abs(t - cut) < HALF_WIPE:
            base, draw = lane_wipe(base, shot(new, cut), t, cut) if t < cut else lane_wipe(shot(old, t), base, t, cut)
            over.append(draw)
    return base, over


def ending(canvas, t):
    """The yellow folds up into the sign, then the name and the credits."""
    canvas.drawColor(INK)
    fold = 1 - out(t, END, END + 0.62, 4)
    settled = (960, 246)
    size = lerp(250, 6200, fold ** 1.5)
    centre = lerp(settled, (960, 540), min(1, fold * 1.6))
    sign(canvas, centre, size, arrow=smooth(t, END + 0.5, END + 0.86))
    p = out(t, END + 0.62, END + 1.05, 4)
    if p > 0:
        canvas.save()
        canvas.clipRect(skia.Rect.MakeXYWH(0, 372, W, 222), True)
        tint = paint(PAPER, 1, ColorFilter=skia.ColorFilters.Blend(PAPER, skia.BlendMode.kSrcIn))
        wordmark(canvas, 960, 480 + 230 * (1 - p), 860, tint)
        canvas.restore()
    for at, text, y, size, weight, color in (
            (1.15, "Play in your browser. No account needed.", 652, 46, "Medium", PAPER),
            (1.45, "play.playroadwright.com", 734, 58, "SemiBold", SUN)):
        q = out(t, END + at, END + at + 0.4)
        if q > 0:
            words(canvas, text, 960, y + 16 * (1 - q), size, weight=weight, color=color, alpha=q)
    # Credits. The rule between them is the middle line of a road.
    from_ = END + 1.85
    q = smooth(t, from_, from_ + 0.7)
    if q > 0:
        # It rolls by until the last note of the music, and stops on whole dashes.
        slow = 0.2
        ahead = 95 * (slow + LAST_HIT - t if t < LAST_HIT else slow * math.exp((LAST_HIT - t) / slow))
        dash = skia.DashPathEffect.Make([34, 26], -ahead % 60)
        reach = 500 * q
        canvas.save()
        canvas.clipRect(skia.Rect.MakeXYWH(960 - reach, 780, 2 * reach, 40), True)
        canvas.drawLine(463, 800, 1457, 800, paint(PAPER, 0.5, Style=skia.Paint.kStroke_Style, StrokeWidth=5, PathEffect=dash))
        canvas.restore()
    for i, text in enumerate(CREDITS):
        q = out(t, from_ + 0.35 + 0.14 * i, from_ + 0.8 + 0.14 * i)
        if q > 0:
            words(canvas, text, 960, 868 + 42 * i + 10 * (1 - q), 29, weight="Medium", color=PAPER, alpha=0.86 * q)


CREDITS = [
    "Music: “Boulevard” by JMHBM (Beat Mekanik), CC BY 4.0, edited for length",
    "Sound: Roadwright, Kenney, Vera de Kok, cori",
    "Every shot was captured in Roadwright. Pointer, captions and highlights added.",
]


def render(t):
    base, over = frame(t) if t < END else (np.zeros((H, W, 3), np.uint8), [])
    pixels = cv2.cvtColor(base, cv2.COLOR_RGB2RGBA)
    canvas = skia.Canvas(pixels, colorType=skia.kRGBA_8888_ColorType)
    for draw in over:
        draw(canvas)
    if t < END:
        captions(canvas, t, LINES)
    else:
        ending(canvas, t)
    return cv2.cvtColor(pixels, cv2.COLOR_RGBA2RGB)


def encode(args):
    first, last, size, crf, preset, path = args
    cv2.setNumThreads(2)
    w, h = size
    process = subprocess.Popen(
        ["ffmpeg", "-y", "-v", "error", "-f", "rawvideo", "-pix_fmt", "rgb24", "-s", f"{w}x{h}", "-r", str(FPS), "-i", "-",
         "-vf", "scale=out_color_matrix=bt709:out_range=tv,format=yuv420p,setsar=1,setparams=colorspace=bt709:color_primaries=bt709:color_trc=bt709:range=tv", "-c:v", "libx264", "-preset", preset, "-crf", str(crf),
         "-threads", "2", "-g", "60", "-bf", "2", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv", path],
        stdin=subprocess.PIPE)
    for i in range(first, last):
        image = render(i / FPS)
        if (w, h) != (W, H):
            image = cv2.resize(image, (w, h), interpolation=cv2.INTER_AREA)
        process.stdin.write(image.tobytes())
    process.stdin.close()
    FOOTAGE.close()
    if process.wait():
        raise RuntimeError("ffmpeg failed on " + path)
    return path


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("what", choices=("picture", "stills"))
    parser.add_argument("--out", required=True)
    parser.add_argument("--size", default="1920x1080")
    parser.add_argument("--from", dest="start", type=float, default=0)
    parser.add_argument("--to", dest="stop", type=float, default=SECONDS)
    parser.add_argument("--jobs", type=int, default=6)
    parser.add_argument("--crf", type=float, default=16)
    parser.add_argument("--preset", default="medium")
    parser.add_argument("--at", default="")
    a = parser.parse_args()
    if a.what == "stills":
        Path(a.out).mkdir(parents=True, exist_ok=True)
        for t in map(float, a.at.split(",")):
            cv2.imwrite(f"{a.out}/{t:06.2f}.jpg", cv2.cvtColor(render(t), cv2.COLOR_RGB2BGR), [cv2.IMWRITE_JPEG_QUALITY, 92])
        FOOTAGE.close()
        return
    size = tuple(map(int, a.size.split("x")))
    first, last = round(a.start * FPS), round(a.stop * FPS)
    with tempfile.TemporaryDirectory(dir=WORK) as folder:
        chunk = 150
        parts = [(i, min(last, i + chunk), size, a.crf, a.preset, f"{folder}/{i:05d}.mp4") for i in range(first, last, chunk)]
        with ProcessPoolExecutor(a.jobs) as pool:
            done = list(pool.map(encode, parts))
        listing = Path(folder, "parts.txt")
        listing.write_text("".join(f"file '{p}'\n" for p in done))
        subprocess.run(["ffmpeg", "-y", "-v", "error", "-f", "concat", "-safe", "0", "-i", str(listing), "-c", "copy", "-movflags", "+faststart", a.out], check=True)


if __name__ == "__main__":
    main()

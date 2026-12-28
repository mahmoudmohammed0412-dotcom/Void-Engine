"""Makes the pictures of the engine. Needs Windows, numpy and Pillow.

    python make.py video <video> <from> <to>   splash.video, the loading screen
    python make.py title <video> <second>      title.jpg, the picture of the start window
    python make.py logo                        icon.res and docs/images/logo.png, from the svg files
"""
import io
import os
import struct
import subprocess
import sys
import tempfile
from pathlib import Path

import numpy as np
from PIL import Image

HERE = Path(__file__).resolve().parent
LOGO_PICTURE = HERE.parents[2] / "docs/images/logo.png"
FRAMES_PER_SECOND = 30
SPLASH_SIZE = (800, 450)
TITLE_PART = (60, 308, 1860, 748)
TITLE_SIZE = (900, 220)
ICON_SIZES = [256, 128, 64, 48, 32, 24, 16]
# from here on down logo_small.svg is used
SIMPLE_SIZE = 48

BROWSER = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft/Edge/Application/msedge.exe"
DRAWN = 1024


def read_frames(video, folder, start, end, rate, size):
    subprocess.run(["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File", HERE / "frames.ps1",
                    "-video", Path(video).resolve(), "-out", folder, "-from", str(start), "-to", str(end),
                    "-fps", str(rate), "-w", str(size[0]), "-h", str(size[1])], check=True)
    return sorted(Path(folder).glob("*.png"))


def jpeg(picture, quality):
    data = io.BytesIO()
    picture.convert("RGB").save(data, "JPEG", quality=quality, optimize=True)
    return data.getvalue()


# JPEG pictures, each one after its size in 4 bytes
def make_video(video, start, end):
    with tempfile.TemporaryDirectory(dir=HERE) as folder, open(HERE / "splash.video", "wb") as out:
        for file in read_frames(video, folder, start, end, FRAMES_PER_SECOND, SPLASH_SIZE):
            with Image.open(file) as picture:
                data = jpeg(picture, 82)
            out.write(struct.pack("<I", len(data)) + data)


def make_title(video, second):
    with tempfile.TemporaryDirectory(dir=HERE) as folder:
        file = read_frames(video, folder, second, second + 0.01, 60, (1920, 1080))[0]
        with Image.open(file) as picture:
            title = picture.convert("RGB").crop(TITLE_PART).resize(TITLE_SIZE, Image.LANCZOS)
    (HERE / "title.jpg").write_bytes(jpeg(title, 92))


def draw(name):
    """Edge draws the file, because Pillow cannot read svg."""
    with tempfile.TemporaryDirectory(dir=HERE, ignore_cleanup_errors=True) as folder:
        page, picture = Path(folder) / "page.html", Path(folder) / "logo.png"
        page.write_text(f"<body style='margin:0'>{(HERE / name).read_text(encoding='utf8')}", encoding="utf8")
        subprocess.run([BROWSER, "--headless=new", "--disable-gpu", "--hide-scrollbars", "--no-first-run",
                        "--disable-extensions", "--disable-background-networking", "--disable-component-update",
                        "--disable-sync", f"--user-data-dir={folder}/profile",
                        "--default-background-color=00000000", f"--window-size={DRAWN},{DRAWN}",
                        f"--screenshot={picture}", page.as_uri()], check=True, capture_output=True, timeout=60)
        with Image.open(picture) as logo:
            return logo.convert("RGBA")


def scaled(logo, size):
    # the clear parts must not make the edges dark
    return logo.convert("RGBa").resize((size, size), Image.LANCZOS).convert("RGBA")


# ---- icon.res

def png(picture):
    data = io.BytesIO()
    picture.save(data, "PNG", optimize=True)
    return data.getvalue()


def bitmap(picture):
    size = picture.width
    header = struct.pack("<IiiHH6I", 40, size, size * 2, 1, 32, *[0] * 6)
    rows = np.asarray(picture)[::-1, :, [2, 1, 0, 3]].tobytes()
    return header + rows + bytes((size + 31) // 32 * 4 * size)


def resource(data, kind, name, flags):
    head = struct.pack("<HH", 0xFFFF, kind)
    head += (name + "\0").encode("utf-16-le") if isinstance(name, str) else struct.pack("<HH", 0xFFFF, name)
    head += bytes(-len(head) % 4)
    head += struct.pack("<IHHII", 0, flags, 0x409, 0, 0)
    whole = struct.pack("<II", len(data), len(head) + 8) + head + data
    return whole + bytes(-len(whole) % 4)


def make_logo():
    full, simple = draw("logo.svg"), draw("logo_small.svg")
    LOGO_PICTURE.write_bytes(png(scaled(full, 512)))
    file = struct.pack("<8I", 0, 32, 0xFFFF, 0xFFFF, 0, 0, 0, 0)
    group = struct.pack("<HHH", 0, 1, len(ICON_SIZES))
    for index, size in enumerate(ICON_SIZES, 1):
        picture = scaled(simple if size <= SIMPLE_SIZE else full, size)
        data = png(picture) if size == 256 else bitmap(picture)
        file += resource(data, 3, index, 0x1010)
        group += struct.pack("<BBHHHIH", size % 256, size % 256, 0, 1, 32, len(data), index)
    (HERE / "icon.res").write_bytes(file + resource(group, 14, "GLFW_ICON", 0x1030))


if __name__ == "__main__":
    match sys.argv[1:]:
        case ["video", video, start, end]:
            make_video(video, float(start), float(end))
        case ["title", video, second]:
            make_title(video, float(second))
        case ["logo"]:
            make_logo()
        case _:
            sys.exit(__doc__)

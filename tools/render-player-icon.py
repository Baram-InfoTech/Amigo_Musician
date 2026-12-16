"""Derive an Android launcher's color and themed layers from its Ubuntu SVG."""
import argparse
import re
from pathlib import Path
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
RES = ROOT / "android/res"
SVG = "{http://www.w3.org/2000/svg}"
ANDROID = "http://schemas.android.com/apk/res/android"
AAPT = "http://schemas.android.com/aapt"
ET.register_namespace("android", ANDROID)
ET.register_namespace("aapt", AAPT)
silhouettes = {
    "player": (("record", "jacket"), ("play", "spindle")),
    "instrument": (("body", "neck", "tuners"), ("pickup", "bridge")),
}
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("app", choices=silhouettes, nargs="?", default="player")
app = parser.parse_args().app
prefix = "amigo_" + app
source_file = Path(f"packaging/linux/amigo-{app}.svg")
source = ET.parse(ROOT / source_file).getroot()
elements = {e.get("id"): e for e in source.iter() if e.get("id")}


def attrs(**values):
    return {f"{{{ANDROID}}}{key}": value for key, value in values.items()}


def vector():
    return ET.Element("vector", attrs(width="108dp", height="108dp", viewportWidth="128", viewportHeight="128"))


def logo_group(root):
    transform = attrs(pivotX="64", pivotY="64", scaleX="0.74", scaleY="0.74")
    rotation = elements["mark"].get("transform")
    if rotation:
        match = re.fullmatch(r"rotate\((-?[0-9.]+) 64 64\)", rotation)
        if not match:
            raise ValueError(f"Unsupported mark transform in {source_file}: {rotation}")
        transform.update(attrs(rotation=match[1]))
    return ET.SubElement(root, "group", transform)


def colored_path(parent, data, fill):
    path = ET.SubElement(parent, "path", attrs(pathData=data))
    if fill.startswith("#"):
        path.set(f"{{{ANDROID}}}fillColor", fill)
        return
    gradient = elements[fill.removeprefix("url(#").removesuffix(")")]
    paint = ET.SubElement(path, f"{{{AAPT}}}attr", name="android:fillColor")
    grad = ET.SubElement(paint, "gradient", attrs(type="linear", startX=gradient.attrib["x1"],
        startY=gradient.attrib["y1"], endX=gradient.attrib["x2"], endY=gradient.attrib["y2"]))
    for stop in gradient.findall(SVG + "stop"):
        ET.SubElement(grad, "item", attrs(offset=stop.attrib["offset"], color=stop.attrib["stop-color"]))


def save(name, root, folder="drawable"):
    directory = RES / folder
    directory.mkdir(parents=True, exist_ok=True)
    ET.indent(root)
    (directory / (name + ".xml")).write_text(
        f"<!-- Generated from {source_file.as_posix()} by make icons. -->\n"
        + ET.tostring(root, encoding="unicode") + "\n", encoding="utf-8")


background = vector()
colored_path(background, "M0 0H128V128H0Z", elements["tile"].attrib["fill"])
save(prefix + "_background", background)
foreground = vector()
group = logo_group(foreground)
for path in elements["mark"]:
    colored_path(group, path.attrib["d"], path.attrib["fill"])
save(prefix + "_foreground", foreground)

# Cutouts keep the small identifying details visible in single-color themes.
outline_ids, cutout_ids = silhouettes[app]
mono = vector()
group = logo_group(mono)
cutouts = " ".join(elements[key].attrib["d"] for key in cutout_ids)
ET.SubElement(group, "clip-path", attrs(fillType="evenOdd", pathData="M0 0H128V128H0Z " + cutouts))
for key in outline_ids:
    colored_path(group, elements[key].attrib["d"], "#ffffff")
save(prefix + "_mono", mono)

adaptive = ET.Element("adaptive-icon")
for layer in ("background", "foreground"):
    ET.SubElement(adaptive, layer, attrs(drawable=f"@drawable/{prefix}_{layer}"))
save(prefix, adaptive)
ET.SubElement(adaptive, "monochrome", attrs(drawable=f"@drawable/{prefix}_mono"))
save(prefix, adaptive, "drawable-v33")

"""Build the four offline Instrument presets from the redistribution edition AMIs."""
import argparse
from collections import deque
from copy import deepcopy
import json
from pathlib import Path
from tempfile import TemporaryDirectory
from zipfile import ZIP_STORED, ZIP_ZSTANDARD, ZipFile, ZipInfo


PRESETS = {
    "Amigo-Tyroland": {
        "keys": "Upright Piano [1:0]",
        "strings": "Fingered Bass 2 [1:33]",
        "wind": "Flute Expressive [2:73]",
    },
    "Amigo-Matrix": {"drums": "STANDARD 1 [128:0]"},
}

# Measured together on the stock touch layouts, including a four-note piano chord.
LEVELS = {"keys": 0.64, "strings": 0.55, "wind": 1.40, "drums": 1.0}


def keyboard_range(patch, kind):
    """Keep all 128 editable pad mappings, including the old out-of-kit snare."""
    regions = patch["regions"]
    low = min(r["keys"][0] for r in regions)
    high = max(r["keys"][1] for r in regions)
    if kind != "drums":
        for region in regions:
            left, right = region["keys"]
            region["keys"] = [0 if left == low else left, 127 if right == high else right]
        return
    missing = [key for key in range(128)
               if not any(r["keys"][0] <= key <= r["keys"][1] for r in regions)]
    snare = [r for r in regions if r["keys"][0] <= 38 <= r["keys"][1]]
    for key in missing:
        patch.setdefault("note_map", {})[str(key)] = 38
        regions.extend(r | {"keys": [key, key]} for r in snare)


def make_tone(source, manifest, root, kind, provenance, output):
    # Keep region order and shared samples. The compressed audio is copied byte for byte.
    pending = deque([root])
    patch_ids, sample_ids, patches = {}, {}, []
    while pending:
        old = pending.popleft()
        if old in patch_ids:
            continue
        patch = deepcopy(manifest["patches"][old])
        patch_ids[old] = len(patches)
        patches.append(patch)
        patch["sample"] = sample_ids.setdefault(patch["sample"], len(sample_ids))
        pending.extend(r["target"] for r in patch.get("regions", []))
        pending.extend(patch.get("keymap", {}).values())
        if kind == "drums":
            patch.update(mode="OneShot", fade_on_release=False)

    for patch in patches:
        for region in patch.get("regions", []):
            region["target"] = patch_ids[region["target"]]
        for key, old in patch.get("keymap", {}).items():
            patch["keymap"][key] = patch_ids[old]
    keyboard_range(patches[0], kind)
    for region in patches[0]["regions"]:
        region["gain"] *= LEVELS[kind]
    samples = [manifest["samples"][i].copy() for i in sample_ids]
    owners = [sample.pop("pcm_ref", old) for old, sample in zip(sample_ids, samples)]
    bank = dict(version=1, roots=[0], patches=patches, samples=samples)

    def put(archive, name, data, method=ZIP_ZSTANDARD):
        archive.writestr(ZipInfo(name), data, compress_type=method, compresslevel=12 if method == ZIP_ZSTANDARD else None)

    with ZipFile(output, "w") as archive:
        put(archive, "instruments.json", json.dumps(bank, ensure_ascii=False, separators=(",", ":")))
        for old, new in sample_ids.items():
            if samples[new]["codec"] != "flac":
                raise ValueError(f"{kind} sample {old} is not a published FLAC recording")
            put(archive, f"samples/{new}.flac", source.read(f"samples/{owners[new]}.flac"), ZIP_STORED)
        credits = ["credits/source/copyright", "credits/source/README"]
        if kind == "keys":
            credits.append("credits/VCSL-1.2.2-RC/README.md")
        for name in credits:
            put(archive, name, source.read(name))
        put(archive, "credits/selection.json", json.dumps(provenance, ensure_ascii=False, indent=2))
    print(f"{kind}: {len(samples)} samples, {output.stat().st_size:,} bytes")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("replacements", type=Path, help="dist/concert-banks/replacements")
    parser.add_argument("output", type=Path, help="android/assets/sounds")
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)
    with TemporaryDirectory(dir=args.output) as directory:
        staging = Path(directory)
        for name, tones in PRESETS.items():
            with ZipFile(args.replacements / (name + ".ami")) as source:
                manifest = json.loads(source.read("instruments.json"))
                donors = json.loads(source.read("credits/preset-map.json"))
                roots = {manifest["patches"][i]["name"]: i for i in manifest["roots"]}
                for kind, label in tones.items():
                    preset, address = label.rsplit(" [", 1)
                    bank, program = map(int, address.rstrip("]").split(":"))
                    donor = next(r for r in donors if (r["requested"], r["bank"], r["program"]) == (preset, bank, program))
                    make_tone(source, manifest, roots[label], kind,
                              dict(edition="redistribution replacement", bank=name + ".ami", preset=label, source=donor),
                              staging / (kind + ".ami"))
        for path in staging.iterdir():
            path.replace(args.output / path.name)


if __name__ == "__main__":
    main()

"""Pack a chamber bank performance into a standalone AMM with its matching PCM layers."""
from collections import defaultdict
import json
import subprocess
from zipfile import ZipFile, ZIP_ZSTANDARD


def write_song(source, output, arrange_song, *, alternatives=()):
    with ZipFile(source) as bank_file, ZipFile(output, "w", ZIP_ZSTANDARD, compresslevel=9) as song:
        bank = json.loads(bank_file.read("instruments.json"))
        tracks, controls, title, bpm, details = arrange_song(bank)
        selected = defaultdict(set)
        for track in tracks:
            selected[track["patch"]].update((n["key"], n["strength"]) for n in track["notes"])
        techniques = defaultdict(lambda: {0})
        for entry in controls:
            mix = entry["action"].get("Mix", {})
            if mix.get("parameter") == "Technique":
                for t in mix["tracks"]:
                    techniques[tracks[t]["patch"]].add(round(mix["percent"]))
        roots = {bank["patches"][i]["name"]: i for i in bank["roots"]}
        for original, alternate in alternatives:
            if original in roots and alternate in roots and roots[original] in selected:
                src, dst = roots[original], roots[alternate]
                selected[dst].update(selected[src])
                techniques[dst].update(techniques[src])
                # The arrangement can extend edge zones beyond the bank's recorded range.
                # Mirror those zones with the other section's playback settings.
                patches = bank["patches"]
                targets = {(r["technique"], patches[r["target"]]["sample"]): r["target"]
                           for r in patches[dst]["regions"]}
                patches[dst]["regions"] = [
                    r | {"target": targets[r["technique"], patches[r["target"]]["sample"]]}
                    for r in patches[src]["regions"]]
        keep = set(selected)
        for root, notes in selected.items():
            patch = bank["patches"][root]
            patch["regions"] = [r for r in patch["regions"] if r["technique"] in techniques[root] and any(
                r["keys"][0] <= k <= r["keys"][1] and r["strength"][0] <= v <= r["strength"][1]
                for k, v in notes)]
            patch["techniques"] = patch["techniques"][:max(techniques[root])+1]
            patch["switches"] = {k:v for k,v in patch["switches"].items() if v in techniques[root]}
            keep.update(r["target"] for r in patch["regions"])
        mapping = {old: new for new, old in enumerate(sorted(keep))}
        patches = [bank["patches"][i] for i in mapping]
        samples = []
        indices = {}
        for patch in patches:
            for region in patch.get("regions", []):
                region["target"] = mapping[region["target"]]
            old = patch["sample"]
            if old not in indices:
                indices[old] = len(samples)
                sample = bank["samples"][old].copy()
                owner = sample.pop("pcm_ref", old)
                codec = sample.pop("codec")
                frames = sample.pop("frames")
                if codec == "flac":
                    fmt = {"I16":"s16le", "F32":"f32le"}[sample["format"]]
                    pcm = subprocess.run(["ffmpeg", "-v", "error", "-i", "pipe:0", "-f", fmt,
                                          "pipe:1"], input=bank_file.read(f"samples/{owner}.flac"),
                                         capture_output=True, check=True).stdout
                else:
                    pcm = bank_file.read(f"samples/{owner}.pcm")
                assert len(pcm) == frames * sample["channels"] * {"I16":2, "F32":4}[sample["format"]]
                song.writestr(f"samples/{len(samples)}.pcm", pcm)
                samples.append(dict(sample, codec="zstd", frames=frames))
            patch["sample"] = indices[old]
        for track in tracks:
            track["patch"] = mapping[track["patch"]]
        for name in bank_file.namelist():
            if name.startswith("credits/"):
                song.writestr(name, bank_file.read(name))
        manifest = dict(version=1, title=title, bpm=bpm, patches=patches, samples=samples,
                        tracks=tracks, controls=controls, details=details)
        song.writestr("song.json", json.dumps(manifest, ensure_ascii=False))
        print(len(tracks), "tracks,", sum(len(t["notes"]) for t in tracks), "notes,", len(samples), "samples")

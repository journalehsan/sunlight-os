#!/usr/bin/env python3
"""Generate isolated qualified Markdown, preserving reviewed Thinking anchors."""
import shutil

# Two distinct minerals and terrain terms per entry produce overlapping words
# as well as a unique lookup key. Text, links and measurements vary by seed.
TERRAIN = ("estuary", "upland", "floodplain", "basin", "headland", "fen", "ridge")
MATERIAL = ("granite", "basalt", "shale", "slate", "sandstone", "gneiss", "quartz")


def generate(root, count, reviewed):
    root.mkdir(mode=0o700)
    anchors = []
    for line in (reviewed / "qualification.tsv").read_text().splitlines():
        if line.startswith("#") or not line.strip():
            continue
        document, path, status = line.split("\t")
        if document in {"WOK-SUN-002", "WOK-SUN-003", "WOK-SUN-006"}:
            anchors.append(line)
            destination = root / path
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(reviewed / path, destination)
    if len(anchors) != 3 or count <= len(anchors):
        raise ValueError("reviewed startup anchors are required")

    synthetic_count = count - len(anchors)
    with (root / "qualification.tsv").open("x") as manifest:
        manifest.write("\n".join(anchors) + "\n")
        for i in range(synthetic_count):
            key = f"waypost{i:06d}"
            downstream = (i * 13 + 19) % synthetic_count
            if downstream == i:
                downstream = (i + 1) % synthetic_count
            path = f"stations/{i // 1000:03d}/{key}.md"
            destination = root / path
            destination.parent.mkdir(parents=True, exist_ok=True)
            terrain = TERRAIN[i % len(TERRAIN)]
            material = MATERIAL[(i * 11 + i // 7) % len(MATERIAL)]
            capacity = 40 + (17 * i) % 3100
            temperature = -8 + (31 * i) % 49
            text = (
                f"# {key} survey\n\n"
                f"The {key} reservoir occupies a {terrain} site with a {material} intake. "
                f"Surveyors recorded a capacity of {capacity} cubic metres and a water "
                f"temperature of {temperature} degrees Celsius. The operating register "
                f"also lists the station as {material}-{i:06d}.\n\n"
                f"## Downstream link\n\n"
                f"Water from station {key} flows to waypost{downstream:06d} "
                f"through a {113 + (i * 37) % 4973} metre conduit.\n"
            )
            if i == 2:
                text += "\nA second survey reports waypost000001 capacity as 99 cubic metres.\n"
            if i == 3:
                text += "\nThe upstream allocation record omits the reservoir capacity.\n"
            destination.write_text(text, encoding="utf-8")
            manifest.write(f"OWL-BENCH-{i:06d}\t{path}\tqualified\n")

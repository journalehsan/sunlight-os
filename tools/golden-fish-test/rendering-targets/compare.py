"""Lossless screenshot comparisons and selected document diagnostics."""

from collections import Counter, defaultdict
import json
from pathlib import Path
import re
from statistics import median

from PIL import Image, ImageChops


def write_json(path, value):
    path.write_text(json.dumps(value, indent=2, ensure_ascii=False) + "\n")


def pixels(delta):
    red, green, blue = delta.split()
    maximum = ImageChops.lighter(ImageChops.lighter(red, green), blue)
    histogram = maximum.histogram()
    count = delta.width * delta.height
    different = count - histogram[0]
    return {
        "pixels": count, "differing_pixels": different,
        "differing_percent": 100 * different / count,
        "mean_absolute_rgb_channel_difference": sum(
            i % 256 * n for i, n in enumerate(delta.histogram())
        ) / (count * 3),
        "maximum_channel_difference": maximum.getextrema()[1],
    }


def visual(first, second, output, size, regions):
    if not first.is_file() or not second.is_file():
        return {"outcome": "BLOCKED", "reason": "missing screenshot"}
    with Image.open(first) as actual, Image.open(second) as reference:
        if actual.size != tuple(size) or reference.size != tuple(size):
            return {"outcome": "FAIL", "reason": "unmatched image dimensions",
                    "sizes": [actual.size, reference.size]}
        actual, reference = actual.convert("RGB"), reference.convert("RGB")
    delta = ImageChops.difference(actual, reference)
    delta.save(output / "diff.png")
    pair = Image.new("RGB", (size[0] * 2, size[1]))
    pair.paste(actual, (0, 0))
    pair.paste(reference, (size[0], 0))
    pair.save(output / "side-by-side.png")
    result = pixels(delta)
    result["regions"] = {
        label: pixels(delta.crop(tuple(round(a * size[i % 2]) for i, a in enumerate(box))))
        for label, box in regions.items()
    }
    return result | {"outcome": "PASS", "channel_tolerance": 0}


def select_nodes(nodes, selector):
    """Diagnostic lookup for the manifest's simple ID, class and tag selectors."""
    def matches(node, pattern):
        if not node or node["type"] != "element":
            return False
        head, *parts = re.split(r"(?=[.#])", pattern)
        return (not head or node["tag"] == head) and all(
            node["attributes"].get("id") == part[1:] if part[0] == "#"
            else part[1:] in node["attributes"].get("class", "").split()
            for part in parts
        )

    def chain(node, pieces):
        if not matches(node, pieces[-1]):
            return False
        if len(pieces) == 1:
            return True
        parent = nodes.get(node["parent"])
        if pieces[-2] == ">":
            return chain(parent, pieces[:-2])
        while parent:
            if chain(parent, pieces[:-1]):
                return True
            parent = nodes.get(parent["parent"])
        return False

    pieces = selector.split()
    return [node for node in nodes.values() if chain(node, pieces)]


def geometry(report, selectors, properties):
    inspection = report.get("inspection") or {}
    nodes = {
        node["id"]: node | {"attributes": {
            a["name"]: a["value"] for a in node["attributes"] or []
        }}
        for node in inspection.get("dom", {}).get("nodes", [])
    }
    styles = {entry["node"]: {p["property"]: p["value"] for p in entry["computed"]}
              for entry in inspection.get("style", {}).get("elements", [])}
    boxes = defaultdict(list)
    for box in inspection.get("layout", {}).get("boxes", []):
        boxes[box["node"]].append(box["border"])
    data = {}
    for selector in selectors:
        data[selector] = []
        for node in select_nodes(nodes, selector):
            node_id = node["id"]
            style = styles.get(node_id, {})
            data[selector].append({
                "tag": node["tag"], "attributes": node["attributes"],
                "rect": boxes[node_id][0] if len(boxes[node_id]) == 1 else None,
                "boxes": len(boxes[node_id]),
                "style": {p: style[p] for p in properties if p in style},
            })
    return data


def color(value):
    rgb = re.fullmatch(r"rgb\((\d+), (\d+), (\d+)\)", value or "")
    return "#" + "".join(f"{int(channel):02x}" for channel in rgb.groups()) if rgb else value


def reference_checks(assertions, info):
    results = []
    elements = info["elements"]
    for request in assertions:
        kind = request["type"]
        hits = elements.get(request.get("selector"), [])
        single = hits[0] if len(hits) == 1 else {}
        expected = request.get("expected", True)
        if kind == "count":
            observed = len(hits)
        elif kind == "text":
            observed = single.get("text")
        elif kind == "attribute":
            observed = single.get("attributes", {}).get(request["name"])
        elif kind == "parent":
            observed = single.get("parent") == request["parent"]
        elif kind == "style":
            observed = color(single.get("style", {}).get(request["property"]))
        elif kind == "geometry":
            observed = single.get("rect", {}).get(request["field"])
        elif kind == "resource":
            assets = [r for r in info["resources"] if r["name"].endswith("/" + request["url"])]
            observed = "loaded" if assets and all(r.get("responseStatus") == 200 for r in assets) else None
        elif kind == "contains":
            outer, inner = (elements.get(request[key], []) for key in ("outer", "inner"))
            if len(outer) == len(inner) == 1:
                outer, inner = outer[0]["rect"], inner[0]["rect"]
                observed = all(outer[a] <= inner[a] and
                           inner[a] + inner[d] <= outer[a] + outer[d]
                               for a, d in (("x", "width"), ("y", "height")))
            else:
                observed = False
        elif kind == "position":
            others = elements.get(request["relative_to"], [])
            axis, length, inverse = {
                "right_of": ("x", "width", False), "left_of": ("x", "width", True),
                "below": ("y", "height", False), "above": ("y", "height", True),
            }[request["relation"]]
            if single and len(others) == 1:
                box, other = single["rect"], others[0]["rect"]
                near, far = (box, other) if inverse else (other, box)
                observed = near[axis] + near[length] <= far[axis] + 1
            else:
                observed = False
        else:
            raise ValueError(f"Unknown reference assertion {kind}")
        passed = observed == expected
        if kind == "geometry" and observed is not None:
            passed = abs(observed - expected) <= request.get("tolerance", 0)
        results.append({"request": request, "observed": observed,
                        "outcome": "PASS" if passed else "FAIL"})
    return results


def additional_checks(checks, elements, scrollable, width):
    results = []
    for request in checks:
        kind = request["type"]
        if kind == "scrollable":
            observed = scrollable
            passed = observed is request["expected"]
        elif kind == "min_count":
            observed = len(elements[request["selector"]])
            passed = observed >= request["expected"]
        elif kind == "min_box_width":
            hits = elements[request["selector"]]
            observed = [entry["rect"]["width"] if entry["rect"] else None for entry in hits]
            passed = bool(observed) and all(value is not None and value >= request["expected"]
                                            for value in observed)
        elif kind in ("box_widths", "box_heights", "horizontal_gaps", "outer_horizontal_gap"):
            boxes = [entry["rect"] for entry in elements[request["selector"]] if entry["rect"]]
            if kind == "box_widths":
                observed = [box["width"] for box in boxes]
            elif kind == "box_heights":
                observed = [box["height"] for box in boxes]
            else:
                visible = sorted((box for box in boxes if box["width"] > 0), key=lambda box: box["x"])
                if kind == "outer_horizontal_gap" and len(visible) >= 2:
                    visible = [visible[0], visible[-1]]
                observed = [right["x"] - left["x"] - left["width"]
                            for left, right in zip(visible, visible[1:])]
            expected = request["expected"]
            passed = len(observed) == len(expected) and all(
                abs(actual - target) <= request.get("tolerance", 0)
                for actual, target in zip(observed, expected)
            )
        elif kind == "horizontal_fit":
            hits = elements[request["selector"]]
            rect = hits[0]["rect"] if len(hits) == 1 else None
            observed = bool(rect and rect["width"] > 0 and rect["x"] >= -1
                            and rect["x"] + rect["width"] <= width + 1)
            passed = observed is request["expected"]
        else:
            raise ValueError(f"Unknown structural check {kind}")
        results.append({"request": request, "observed": observed,
                        "outcome": "PASS" if passed else "FAIL"})
    return results


def differences(gf, firefox):
    result = {}
    for selector, nodes in gf.items():
        others = firefox.get(selector, [])
        pairs = []
        for left, right in zip(nodes, others):
            a, b = left["rect"], right["rect"]
            pairs.append({
                "rect_delta_golden_fish_minus_firefox_css_px":
                    {axis: round(a[axis] - b[axis], 3) for axis in a} if a and b else None,
                "style_differences": {
                    key: [value, right["style"][key]] for key, value in left["style"].items()
                    if key in right["style"] and color(value) != color(right["style"][key])
                },
                "firefox_style_without_golden_fish_value": sorted(
                    right["style"].keys() - left["style"].keys()
                ),
            })
        result[selector] = {
            "golden_fish_count": len(nodes), "firefox_count": len(others), "pairs": pairs,
        }
    return result


def timings(samples):
    return {
        key: {"samples": len(series), "median": median(series), "min": min(series),
              "max": max(series)}
        for key in sorted({key for row in samples for key in row})
        if (series := [row[key] for row in samples if key in row])
    }


def check_counts(checks):
    return dict(Counter(check["outcome"] for check in checks))


def history(base, current):
    previous = {entry["key"]: entry for entry in base["cases"]}
    changed_reference = base["reference"] != current["reference"]
    changed_environment = base["environment"] != current["environment"]
    rows = []
    for case in current["cases"]:
        key = case["key"]
        old = previous.pop(key, None)
        if old is None:
            rows.append({"key": key, "status": "ADDED_COVERAGE", "current": case["summary"]})
            continue
        if old["contract_sha256"] != case["contract_sha256"]:
            rows.append({"key": key, "status": "CHANGED_CONTRACT",
                         "baseline": old["summary"], "current": case["summary"]})
            continue
        a, b = old["summary"], case["summary"]
        before = a.get("initial_differing_percent")
        after = b.get("initial_differing_percent")
        timing_delta = {}
        if not changed_environment and old["configuration"] == case["configuration"]:
            for name in old["performance"].get("golden_fish_us", {}):
                other = case["performance"].get("golden_fish_us", {}).get(name)
                prior = old["performance"]["golden_fish_us"][name]
                if other and prior["samples"] == other["samples"]:
                    timing_delta[name] = other["median"] - prior["median"]
        comparable_visual = (not changed_reference and not changed_environment and
                             old["configuration"] == case["configuration"])
        rows.append({
            "key": key, "status": "COMPARED", "baseline": a, "current": b,
            "initial_differing_percentage_point_delta": (
                after - before if comparable_visual and before is not None and after is not None else None
            ),
            "median_golden_fish_timing_delta_us": timing_delta,
        })
    rows.extend({"key": key, "status": "NOT_IN_CURRENT_RUN"} for key in sorted(previous))
    return {"schema_version": 1, "baseline": base["run_id"], "current": current["run_id"],
            "reference_changed": changed_reference, "environment_changed": changed_environment,
            "rows": rows}


def markdown(results, results_path, destination, baseline=None):
    """Build Markdown with links relative to the chosen report location."""
    import os
    def link(label, artifact):
        path = results_path.parent / artifact
        relative = os.path.relpath(path, destination.parent)
        return f"[{label}](<{relative}>)"

    lines = ["# Golden Fish rendering targets", "", f"Run `{results['run_id']}`",
             "", f"Reference `{results['reference'].get('version', 'unavailable')}` · "
             f"fixture revision `{results['collection_revision']}`",
             "", "| Target / viewport | Rendering evidence | Golden Fish structure | Golden Fish interaction | Reftest | Initial differing pixels |",
             "| --- | --- | --- | --- | --- | ---: |"]
    for case in results["cases"]:
        s = case["summary"]
        percent = s.get("initial_differing_percent")
        amount = f"{percent:.3f}%" if percent is not None else "—"
        lines.append(f"| {case['key']} | {s['capture']} | {s['structure']} | "
                     f"{s['interaction']} | {s['reftest']} | {amount} |")
    for case in results["cases"]:
        lines += ["", f"## {case['key']}", ""]
        for stage in case["stages"]:
            lines.append(f"### {stage['id']}")
            lines.append("")
            lines.append(" · ".join(link(label, path) for label, path in stage["artifacts"].items()))
            v = stage["visual"]
            if v.get("differing_pixels") is not None:
                lines += ["", f"{v['differing_pixels']:,} differing pixels · "
                          f"mean RGB absolute delta {v['mean_absolute_rgb_channel_difference']:.3f} · "
                          f"max {v['maximum_channel_difference']}"]
            lines += ["", f"Golden Fish checks `{check_counts(stage['golden_checks'])}` · "
                      f"Firefox checks `{check_counts(stage['reference_checks'])}`"]
            for engine, checks in (("Golden Fish", stage["golden_checks"]),
                                   ("Firefox", stage["reference_checks"])):
                for check in checks:
                    if check["outcome"] != "PASS":
                        request = check.get("request", {})
                        description = json.dumps(request, ensure_ascii=False).replace("`", "'")
                        lines.append(f"- {engine} **{check['outcome']}** `{description}` "
                                     f"observed `{check.get('observed')}`")
            for note in stage.get("notes", []):
                lines.append(f"- {note}")
            lines.append("")
        if case["unsupported"]:
            lines.extend(f"- {item}" for item in case["unsupported"])
        for entry in case["findings"]:
            lines.append(f"- {entry}")
        lines += ["", "Median timings and sample counts", "", "| Engine | Measurement | Median | Samples |",
                  "| --- | --- | ---: | ---: |"]
        for engine, stats in case["performance"].items():
            for stage, record in stats.items():
                lines.append(f"| {engine} | {stage} | {record['median']:g} | {record['samples']} |")
    if baseline:
        change = history(baseline, results)
        lines += ["", "## History", "", f"Baseline `{change['baseline']}`",
                  "", f"Reference changed **{change['reference_changed']}**. "
                  f"Environment changed **{change['environment_changed']}**.",
                  "", "| Case | Coverage | Initial visual delta (percentage points) | Structure | Interaction | Reftest |",
                  "| --- | --- | ---: | --- | --- | --- |"]
        for row in change["rows"]:
            delta = row.get("initial_differing_percentage_point_delta")
            state = "—" if delta is None else f"{delta:+.3f}"
            old, new = row.get("baseline", {}), row.get("current", {})
            transitions = " | ".join(f"{old.get(k, '—')} → {new.get(k, '—')}"
                                     for k in ("structure", "interaction", "reftest"))
            lines.append(f"| {row['key']} | {row['status']} | {state} | {transitions} |")
    destination.write_text("\n".join(lines) + "\n")

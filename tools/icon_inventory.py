"""Index theme entries without following directory aliases or modifying artwork."""
import collections
import configparser
import hashlib
import json
from pathlib import Path
import re
import subprocess
import xml.etree.ElementTree as xml

theme = Path("docs/icons/SunlightOS")
metadata = configparser.ConfigParser(interpolation=None)
metadata.read(theme / "index.theme")
consumers = collections.defaultdict(set)
sources = subprocess.check_output(["rg", "--files", "-g", "*.rs", "-g", "!docs/**"], text=True)
for source in sorted(sources.splitlines()):
    data = Path(source).read_text(errors="replace")
    for name in re.findall(r'[\w-]+/(?:\d+|scalable|symbolic)/[\w.+-]+(?:\.svg)?', data):
        consumers[name.removesuffix(".svg") + ".svg"].add(source)
    for name in re.findall(r'[\w.-]+\.(?:png|tga)', data):
        consumers[name].add(source)

entries = []
hashes = {}
names = collections.defaultdict(list)
aliases = collections.defaultdict(list)
features = collections.Counter()
for path in sorted(theme.rglob("*")):
    if not path.is_symlink() and path.is_dir():
        continue
    name = path.relative_to(theme).as_posix()
    if path.parent == theme:
        continue
    directory = str(Path(name).parent)
    section = metadata[directory] if directory in metadata else {}
    item = dict(id="SunlightOS/" + name, path=name, category=name.split("/")[0],
                format=path.suffix[1:], nominal=int(section.get("Size", 0)),
                scale=int(section.get("Scale", 1)), scalable=section.get("Type") == "Scalable",
                symbolic="symbolic" in name, symlink=path.is_symlink(),
                consumers=sorted(consumers[name]), license="README.md#GPL-3.0")
    entries.append(item)
    try:
        target = path.resolve(strict=True).relative_to(theme.resolve()).as_posix()
    except (OSError, RuntimeError, ValueError) as error:
        item["status"] = "cycle" if isinstance(error, RuntimeError) or getattr(error, "errno", 0) == 40 else "broken-or-external"
        continue
    item["canonical"] = target
    if path.is_symlink():
        aliases[target].append(name)
    if not path.is_file() or path.suffix != ".svg":
        item["status"] = "non-svg"
        continue
    names[path.stem].append(name)
    content = path.read_bytes()
    digest = hashlib.sha256(content).hexdigest()
    item["sha256"] = digest
    if digest in hashes:
        item["duplicate_of"] = hashes[digest]
    else:
        hashes[digest] = name
    try:
        tree = xml.fromstring(content)
    except xml.ParseError:
        item["status"] = "invalid-xml"
        continue
    tags = {node.tag.split("}")[-1] for node in tree.iter()}
    flags = tags & {"text", "image", "foreignObject", "filter", "script", "animate", "meshgradient", "pattern", "mask"}
    links = [value for node in tree.iter() for key, value in node.attrib.items() if key.split("}")[-1] == "href"]
    ids = {node.get("id") for node in tree.iter()}
    refs = [value[1:] for value in links if value.startswith("#")] + re.findall(r'url\(#([^)]+)\)', content.decode(errors="replace"))
    if set(refs) - ids:
        flags.add("unresolved-local")
    if any(not value.startswith(("#", "data:")) for value in links) or re.search(rb'url\(["\x27]?(?:https?:|file:)', content):
        flags.add("external")
    features.update(flags)
    item["review"] = sorted(flags)
    item["status"] = "review" if flags else "parsed-only"

for item in entries:
    if item["path"] in aliases:
        item["aliases"] = aliases[item["path"]]
summary = dict(total=len(entries), unique_svg=len(hashes), symlinks=sum(row["symlink"] for row in entries),
               symbolic=sum(row["symbolic"] for row in entries), features=features,
               inherits=metadata["Icon Theme"]["Inherits"], directories={key:dict(metadata[key]) for key in metadata.sections()[1:]},
               **{field:collections.Counter(row[field] for row in entries) for field in ("category", "format", "status")})
print({key:value for key,value in summary.items() if key != "directories"})
output = Path("docs/architecture")
(output / "sunlight-icons-01-inventory.json").write_text(json.dumps(dict(summary=summary, assets=entries), separators=(",", ":")).replace('},{"id":"SunlightOS/', '},\n{"id":"SunlightOS/') + "\n")
migration = []
for name in sorted(subprocess.check_output(["rg", "--files", "-g", "*.[pP][nN][gG]", "-g", "*.[tT][gG][aA]"], text=True).splitlines()):
    path = Path(name)
    kind = "non-icon or documentation"
    if "cursors/" in name:
        kind = "cursor"
    elif ".sunapp/" in name:
        kind = "bundle artwork"
    elif "/icons/" in name:
        kind = "icon candidate"
    candidates = names[path.stem] if kind == "icon candidate" else []
    migration.append(dict(file=name, kind=kind, bytes=path.stat().st_size,
                          consumers=sorted(consumers[path.name]) if path.name != "icon.tga" else [name.split("/")[0]],
                          exact_stem_candidates=candidates, action="compare manually" if candidates else "retain",
                          visual="not verified", runtime="unchanged"))
generators = {}
for name in sources.splitlines():
    if name.endswith("build.rs"):
        data = Path(name).read_text()
        if ".tga" in data:
            generators[name] = dict(outputs=sorted(set(re.findall(r'"([^"\n]+\.tga)"', data))),
                                    fonts=sorted(set(re.findall(r'[\w-]+\.[ot]tf', data))))
(output / "sunlight-icons-01-migration.json").write_text(json.dumps(dict(rasters=migration, generators=generators), indent=2, sort_keys=True) + "\n")

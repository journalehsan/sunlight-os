"""Refresh the pinned offline inputs from official @tabler/icons 3.34.1 and local faces."""
import base64
import hashlib
from pathlib import Path
import sys
import tarfile

from fontTools.ttLib import TTFont

root = Path("sunlight-icons")
theme = Path("docs/icons/SunlightOS")
archive = Path(sys.argv[1])
digest = base64.b64encode(hashlib.sha512(archive.read_bytes()).digest()).decode()
if digest != "9gTnUvd7Fd/DmQgr3MKY+oJLa1RfNsQo8c/ir3TJAWghOuZXodbtbVp0QBY2DxWuuvrSZFys0HEbv1CoiI5y6A==":
    raise ValueError("Unexpected @tabler/icons archive")
package = tarfile.open(archive)
destination = root / "tabler"
destination.mkdir(exist_ok=True)
(destination / "LICENSE").write_bytes(package.extractfile("package/LICENSE").read())
regular = Path("assets/fonts/Material-Icons/MaterialIcons-Regular.ttf")
outlined = Path("assets/fonts/material-symbols/MaterialSymbolsOutlined.ttf")
face = TTFont(regular)
cmap = face.getBestCmap()
letters = {glyph: chr(code) for code, glyph in cmap.items() if code < 128}
ligatures = {
    "".join(letters.get(key, "?") for key in [first] + item.Component): item.LigGlyph
    for table in face["GSUB"].table.LookupList.Lookup[0].SubTable
    for first, items in table.ligatures.items() for item in items
}
symbols = TTFont(outlined).getBestCmap()
files = {regular, outlined, root / "symbols.txt", root / "colors.txt", theme / "index.theme"}
mapping = []
for line in (root / "symbols.txt").read_text().splitlines():
    if len(line.split()) == 1:
        category = line
        continue
    identity, name, tabler = line.split()
    code = other = 0
    if name != "-":
        code = next(key for key, glyph in cmap.items() if glyph == ligatures[name] and key >= 0xe000)
        expected = {"insert_drive_file": "note", "delete_outline": "delete", "people": "group"}.get(name, name)
        other = code if symbols.get(code) == expected else next(key for key, glyph in symbols.items() if glyph == expected)
    if tabler == "sunlight-save-as":
        files.add(root / "extensions/save-as.svg")
    elif tabler != "-":
        asset = destination / (tabler + ".svg")
        asset.write_bytes(package.extractfile("package/icons/outline/" + asset.name).read())
        files.add(asset)
    mapping.append(f"{identity} {category} {name} {code:x} {other:x} {tabler}")
for line in (root / "packs/console.txt").read_text().splitlines():
    asset = destination / (line.split()[1] + ".svg")
    asset.write_bytes(package.extractfile("package/icons/outline/" + asset.name).read())
    files.add(asset)
registry = root / "mapping.lock"
registry.write_text("\n".join(mapping) + "\n")
files.add(registry)
for line in (root / "colors.txt").read_text().splitlines():
    category, directory, *names = line.split()
    for name in names:
        asset = theme / directory / (name.split(":")[0] + ".svg")
        if not asset.resolve(strict=True).is_relative_to(theme.resolve()):
            raise ValueError(asset)
        files.add(asset)
(root / "sources.sha256").write_text("".join(
    f"{hashlib.sha256(path.read_bytes()).hexdigest()}  {path}\n" for path in sorted(files)
))

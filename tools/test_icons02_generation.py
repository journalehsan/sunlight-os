"""Offline black-box generation checks, with no edits to the checkout."""
import hashlib
import shutil
import subprocess
import tempfile
from pathlib import Path

root = Path(__file__).resolve().parents[1]
with tempfile.TemporaryDirectory() as temporary:
    work = Path(temporary)
    icons = work / "sunlight-icons"
    shutil.copytree(root / "sunlight-icons", icons)
    sources = icons / "sources.sha256"
    for line in sources.read_text().splitlines():
        digest, name = line.split("  ")
        if name.startswith("docs/"):
            destination = work / name
            destination.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(root / name, destination)
    dependencies = (icons / "Cargo.toml").read_text().split("[build-dependencies]")[1]
    (icons / "Cargo.toml").write_text(
        '[package]\nname="icons02-check"\nversion="0.1.0"\nedition="2021"\n'
        '[features]\nviewer=[]\ngallery=[]\n[build-dependencies]\n' + dependencies)
    (icons / "src/lib.rs").write_text(
        'pub static DATA:&[u8]=include_bytes!(concat!(env!("OUT_DIR"),"/atlas.bin"));')

    def build(failure=None):
        result = subprocess.run(["cargo", "build", "--offline"], cwd=icons,
                                capture_output=True, text=True)
        if failure:
            assert result.returncode and failure in result.stderr, result.stderr[-1000:]
            return
        assert not result.returncode, result.stderr[-1000:]
        return next(icons.glob("target/debug/build/icons02-check-*/out/atlas.bin")).read_bytes()

    def replace_source(name, data):
        path = work / name
        old = hashlib.sha256(path.read_bytes()).hexdigest()
        path.write_bytes(data)
        sources.write_text(sources.read_text().replace(old + "  " + name,
                           hashlib.sha256(data).hexdigest() + "  " + name))

    original = build()
    pack = icons / "packs/monitor.txt"
    declaration = pack.read_text().rstrip()
    pack.write_text(declaration + "\n18 MissingGlyph\n")
    build("unknown symbols")
    pack.write_text(declaration + "\n19 Overview\n")
    build("sizes.contains")
    pack.write_text(declaration + "\n20 StartService\n")
    assert build() == original
    pack.write_text(declaration)
    name = "sunlight-icons/tabler/player-play.svg"
    source = (work / name).read_bytes()
    replace_source(name, b'<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"/>')
    build("empty mask")
    replace_source(name, source)
    assert build() == original
    print("Reproduced without fonts:", len(original), hashlib.sha256(original).hexdigest())

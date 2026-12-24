"""Check saved Alpha release binaries, notices and pack isolation."""
import hashlib
import json
from pathlib import Path

root = Path("target/icons02")
packs = [path.read_bytes() for path in Path("target/embedded-build/x86_64-unknown-none/release/build").glob("sunlight-icons-*/out/atlas.bin")]
notices = [Path(path).read_bytes() for path in ("sunlight-icons/tabler/LICENSE", "docs/icons/SunlightOS/README.md", "docs/icons/SunlightOS/AUTHORS")]
report = {}
for label in ("production", "viewer", "rollback"):
    image, tasks, resources = [(root / f"{label}.{suffix}").read_bytes() for suffix in ("iso", "tasks", "resources")]
    assert tasks in image and resources in image
    embedded = {data for data in packs if data and data in tasks}
    assert len(embedded) == int(label != "rollback")
    assert (b"Sunlight Icon Viewer" in tasks) == (label == "viewer")
    if label != "rollback":
        assert all(notice in tasks for notice in notices)
    pack = next(iter(embedded), b"")
    assert (len(pack) > 1000000) == (label == "viewer")
    report[label] = {name: {"bytes":len(data),"sha256":hashlib.sha256(data).hexdigest()}
                     for name, data in dict(iso=image,tasks=tasks,resources=resources,pack=pack).items()}
assert len({item["resources"]["sha256"] for item in report.values()}) == 1
print(json.dumps(report, indent=2))

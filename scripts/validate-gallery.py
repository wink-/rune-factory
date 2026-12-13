"""Verify the offline guide embeds this project's exact sources, renders and evidence."""
import base64
import json
import re
import sys
from pathlib import Path

app = Path(sys.argv[1])
build = app / "build"
page = (build / "gallery.html").read_text(encoding="utf-8")
report = json.loads((build / "gallery.json").read_bytes())
if report["status"] != "passed":
    raise ValueError("Gallery rendering failed")
match = re.search(r'<script type="application/json" id="catalog">(.*?)</script>', page, re.S)
if not match or "@@CATALOG@@" in page:
    raise ValueError("Missing embedded gallery")
payload = json.loads(match.group(1))
studio = app / "crates" / (report["app"] + "-studio")
if payload["rev"] != report["rune"] or payload["renders"] != report["scenes"]:
    raise ValueError("Stale gallery report")
if not payload["samples"] or not payload["images"]:
    raise ValueError("Empty gallery")
for sample in payload["samples"]:
    if sample["code"] != (studio / sample["source"]).read_bytes().decode("utf-8"):
        raise ValueError(f"Source mismatch in {sample['id']}")
    for scene in sample["scenes"]:
        if scene not in payload["images"]:
            raise ValueError(f"Missing image for {scene}")
for scene in report["scenes"]:
    if base64.b64decode(payload["images"][scene["scene"]], validate=True) != (app / scene["png"]).read_bytes():
        raise ValueError(f"PNG mismatch for {scene['scene']}")
print(f"Offline gallery passed with {len(payload['samples'])} sources and {len(payload['images'])} PNGs")

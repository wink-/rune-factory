"""Build a portable, offline review page from verified Workbench scenes."""
from pathlib import Path
from html import escape
from hashlib import sha256
import json
import shutil

build = Path(__file__).resolve().parents[1] / "build"
apps = json.loads((build / "apps.json").read_text(encoding="utf-8-sig"))
titles = {
    "explorer": ("SQLite explorer", "Sort a large query, aggregate by city and recover from an error."),
    "portfolio": ("Paper portfolio", "Review simulated holdings, value history and signed price changes."),
    "folders": ("Files", "Navigate folders and copy files without replacing a destination."),
    "projects": ("Project board", "Edit tasks and enforce dependencies before work starts."),
    "automate": ("Text workflow", "Connect transformations, run a chain and undo an edit."),
}
output = build / "apps"
output.mkdir(exist_ok=True)
page = ["""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Rune Workbench</title>
<style>
body{font:16px/1.55 system-ui;color:#19253a;background:#f4f6fa;margin:4% auto;padding:0 20px;max-width:1230px}
h1{font-size:clamp(32px,5vw,60px);letter-spacing:-.05em;margin:0}h2{margin:0;letter-spacing:-.03em}
p{margin:.3em 0 1em;color:#45546c}nav{display:flex;flex-wrap:wrap;gap:8px}
a{color:#18518d;text-decoration:none}nav a{padding:7px 14px;background:white;border-radius:8px}
a:hover{text-decoration:underline}section{padding-top:36px}article{display:grid;gap:18px;grid-template-columns:repeat(auto-fit,minmax(min(100%,460px),1fr))}
figure{margin:0}img{width:100%;height:auto;display:block;border-radius:9px;box-shadow:0 1px 6px #1f35521c}
figcaption{padding:7px;font-size:14px;font-weight:600}small{letter-spacing:.13em;font-weight:700;color:#005855}
</style><body><small>RUNE FACTORY &nbsp; / &nbsp; APPLICATIONS</small><h1>Rune Workbench</h1>
<p>Five desktop apps. Select a snapshot to see it at full size. <a href="apps.json">Verification data</a></p><nav>"""]
for key in apps:
    page.append(f'<a href="#{key}">{titles[key][0]}</a>')
page.append("</nav>")
for key, report in apps.items():
    title, detail = titles[key]
    page.append(f'<section id="{key}"><h2>{title}</h2><p>{detail} <a href="../components/apps/src/bin/{key}.rs">Rust source</a></p><article>')
    for shot in report["scenes"] + [{"scene": "narrow", "png": report["narrow"], "sha256": report["sha256"]}]:
        scene = shot["scene"]
        image = output / f"{key}-{scene}.png"
        source = build.parent / shot["png"]
        data = source.read_bytes()
        if not data.startswith(b"\x89PNG\r\n\x1a\n") or not data.endswith(b"IEND\xaeB\x60\x82"):
            raise ValueError(f"Incomplete snapshot {source}")
        if sha256(data).hexdigest() != shot["sha256"].lower():
            raise ValueError(f"Stale snapshot {source}")
        shutil.copyfile(source, image)
        label = "480 × 600" if scene == "narrow" else scene.capitalize()
        page.append(f'<figure><a href="apps/{image.name}"><img loading="lazy" alt="{escape(title)} · {label}" src="apps/{image.name}" style="max-width:{480 if scene == "narrow" else 1120}px"></a><figcaption>{label}</figcaption></figure>')
    page.append("</article></section>")
(build / "apps.html").write_text("\n".join(page) + "</body></html>", encoding="utf-8")
print("Rune Workbench guide in build/apps.html")

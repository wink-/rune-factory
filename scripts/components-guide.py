"""Build a local side-by-side guide from verified Rune renders and the reuse trial."""
from html import escape
import csv
import json
from pathlib import Path

root = Path(__file__).resolve().parents[1]
out = root / "build"
catalog = json.loads((root / "components/catalog.json").read_text(encoding="utf-8"))
report = json.loads((out / "components.json").read_text(encoding="utf-8"))
if not report["rendered"]:
    raise ValueError("Run check-components.ps1 with rendering enabled")

show = {s["scene"]: s for s in report["scenes"]}
trial = {s["scene"]: s for s in report["reuse"]}
used = set()


def figure(group, name, caption):
    scene = group[name]
    path = root / scene["png"]
    if not path.is_file() or not scene["controls"]:
        raise ValueError(f"Missing evidence for {name}")
    used.add(path)
    src = escape(path.relative_to(out).as_posix())
    controls = "".join(
        f"<li>{escape(key)} · {escape(c['role'])} · {escape(c['name'])}</li>"
        for key, c in scene["controls"].items()
    )
    return f"""<figure><a href="{src}"><img alt="{escape(caption)}" src="{src}"></a>
<figcaption>{escape(caption)}</figcaption>
<details><summary>Verified controls</summary><ul>{controls}</ul></details></figure>"""


def component(item):
    id_ = escape(item["id"])
    images = []
    for name in item["scenes"]:
        for suffix, theme in [("", "dark"), ("-light", "light")]:
            images.append(figure(show, name + suffix, f"{name} · {theme}"))
    if "reuse" in item:
        images.append(figure(trial, item["reuse"], "Print Desk · " + item["reuse"]))
    return f"""<section id="{id_}"><span>{escape(item['maturity'])} · {escape(item['api'])}</span>
<h2>{escape(item['title'])}</h2><p>{escape(item['features'])}.</p>
<p>Built on {escape(item['native'])}. {escape(item['limits'])}</p>
<p><a href="../components/rune-extras/src/{escape(item['source'])}">Rust source</a> ·
<code>rf extras {id_} --json</code></p><div>{''.join(images)}</div></section>"""


nav = "".join(f'<a href="#{c["id"]}">{escape(c["title"])}</a>' for c in catalog["components"])
panels = "".join(component(item) for item in catalog["components"])
extras = "".join(figure(show, k, k) for k in catalog["cases"])
extras += "".join(figure(trial, k, "Print Desk · " + k) for k in ["night", "empty", "matched"])
if len(used) != len(show) + len(trial):
    raise ValueError("Unlinked component scenes")
with (out / "components-performance.csv").open(encoding="utf-8-sig") as f:
    times = "".join("<tr>" + "".join(f"<td>{int(n):,}</td>" for n in row.values()) + "</tr>"
                    for row in csv.DictReader(f))
html = f"""<!doctype html><html lang="en"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>Rune Extras · Component guide</title>
<style>
*{{box-sizing:border-box}}body{{margin:0;background:#f2f5f8;color:#152439;font:16px/1.55 system-ui}}
main{{max-width:1430px;margin:auto;padding:4vw}}h1{{font-size:clamp(36px,6vw,76px);letter-spacing:-.045em}}
h1,h2,p{{margin:0 0 .55em}}h2{{font-size:29px}}a,summary{{color:#036455;cursor:pointer}}span{{color:#046955;font-weight:650}}
nav,div{{display:grid;gap:18px}}nav{{display:flex;flex-wrap:wrap;margin:2em 0}}section{{margin:32px 0;padding:26px;background:white;border-radius:15px}}
div{{grid-template-columns:repeat(auto-fit,minmax(min(340px,100%),1fr))}}figure{{margin:0}}img{{width:100%;border:1px solid #ced9df;border-radius:8px}}
figcaption{{font-weight:650}}details{{font-size:14px;overflow-wrap:anywhere}}td,th{{text-align:right;padding:.55em;border-bottom:1px solid #dce4ea}}
table{{border-collapse:collapse;width:100%}}.scroll{{overflow:auto}}
</style><main><span>Rune Factory · {report['rev'][:10]}</span><h1>Rune Extras</h1>
<p>{len(catalog['components'])} reusable components · {len(show)} showcase scenes · {len(trial)} Print Desk scenes</p>
<p>Open a render at full resolution or expand its checked accessibility controls.
<a href="../components/README.md">Integration notes</a> ·
<a href="../components/showcase/src/tests.rs">Interaction tests</a> ·
<a href="../components/evaluation/press/tests.rs">Print Desk tests</a></p>
<nav>{nav}<a href="#cases">Additional states</a><a href="#performance">Performance</a></nav>
{panels}<section id="cases"><h2>Additional states</h2><div>{extras}</div></section>
<section id="performance"><h2>Grid model performance</h2>
<p>Microseconds on this machine in release mode. Search includes 60 changing queries and resets per size.
These figures exclude rendering and input latency.</p><div class="scroll">
<table><thead><tr><th>Rows</th><th>Index</th><th>Sort</th><th>Median search</th><th>p95 search</th></tr></thead>
<tbody>{times}</tbody></table></div></section></main></html>"""
(out / "components.html").write_text(html, encoding="utf-8")
print(f"Linked {len(used)} verified renders in {out / 'components.html'}")

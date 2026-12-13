"""Check the repository-local skill and YAML without depending on Codex being installed."""
import re
import sys
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / "build/skill-deps"))
import yaml

skill = root / ".agents/skills/rune-builder"
entry = (skill / "SKILL.md").read_text(encoding="utf-8")
prefix, header, body = entry.split("---", 2)
meta = yaml.safe_load(header)
if prefix or meta["name"] != skill.name or not meta["description"].strip() or not body.strip():
    raise ValueError("Invalid skill metadata or empty instructions")
ui = yaml.safe_load((skill / "agents/openai.yaml").read_text(encoding="utf-8"))
if f"${skill.name}" not in ui["interface"]["default_prompt"]:
    raise ValueError("Skill invocation missing from default prompt")
for path in skill.rglob("*.md"):
    for link in re.findall(r"\]\(([^)]+)\)", path.read_text(encoding="utf-8")):
        if "://" not in link and not (path.parent / link.split("#")[0]).is_file():
            raise ValueError(f"Broken skill reference in {path} to {link}")
for path in (root / ".github/workflows").glob("*.y*ml"):
    if not yaml.safe_load(path.read_text(encoding="utf-8"))["jobs"]:
        raise ValueError(f"Missing workflow jobs in {path}")
print("Skill, references and workflow YAML passed")

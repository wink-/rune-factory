"""Preview a Rune capture matrix. Use --run only after reviewing the exact headless executable."""
import argparse
from itertools import product
import json
import math
from pathlib import Path
import re
import struct
import subprocess
import sys

from isolated_test import add_options, isolated


def parse(argv):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", type=Path, required=True, help="reviewed native Rune executable")
    parser.add_argument("--rf", type=Path, required=True, help="path to the trusted Factory CLI")
    parser.add_argument("--out", type=Path, required=True, help="new output directory")
    parser.add_argument("--scenes", nargs="+", required=True)
    parser.add_argument("--sizes", nargs="+", required=True, help="WIDTHxHEIGHT in points")
    parser.add_argument("--themes", nargs="+", choices=["light", "dark"], required=True)
    parser.add_argument("--scale", type=float, required=True)
    parser.add_argument("--settle", choices=["on", "off"], required=True)
    parser.add_argument("--timeout", type=int, default=120, help="seconds per invocation")
    parser.add_argument("--run", action="store_true", help="execute the previewed matrix")
    add_options(parser)
    args = parser.parse_args(argv)
    if not math.isfinite(args.scale) or args.scale <= 0 or args.timeout <= 0:
        parser.error("scale and timeout must be positive and finite")
    for scene in args.scenes:
        if not re.fullmatch("[A-Za-z0-9][A-Za-z0-9_-]*", scene):
            parser.error("use scene identifiers without paths or flags")
    for size in args.sizes:
        if not re.fullmatch("[1-9][0-9]*x[1-9][0-9]*", size):
            parser.error("invalid size, expected WIDTHxHEIGHT")
    for items in (args.scenes, args.sizes, args.themes):
        if len(items) != len(set(v.lower() for v in items)):
            parser.error("duplicate case")
    args.exe, args.rf, args.out = (p.resolve() for p in (args.exe, args.rf, args.out))
    for path in (args.exe, args.rf):
        if not path.is_file() or path.suffix.lower() in (".bat", ".cmd", ".ps1", ".sh"):
            parser.error(f"expected a native executable file at {path}")
    return args


def commands(args, trees, scene, size, theme):
    stem = f"{scene}-{size}-{theme}"
    flags = ["--scene", scene, "--size", size, "--theme", theme, "--scale", str(args.scale)]
    if args.settle == "on":
        flags.append("--settle")
    yield [str(args.exe), "--tree", str(trees / (stem + ".json")), *flags]
    yield [str(args.exe), "--snap", str(args.out / "png" / (stem + ".png")), *flags]


def audit_command(args, trees):
    return [str(args.rf), "audit", "all", "--tree", str(trees), "--group", "--json"]


def save(path, data):
    pending = path.with_suffix(".tmp")
    pending.write_text(json.dumps(data, indent=2) + "\n", encoding="utf8")
    pending.replace(path)


def validate(tree, png, case, scale):
    size = [int(v) for v in case["size"].split("x")]
    data = json.loads(tree.read_bytes())
    if (data.get("viewport") != size or data.get("dark_system") is not (case["theme"] == "dark")
            or not math.isclose(data.get("scale", 0), scale, rel_tol=1e-6)):
        raise ValueError("capture conditions differ from request")
    with png.open("rb") as stream:
        head = stream.read(24)
        stream.seek(-8, 2)
        end = stream.read()
    if (len(head) != 24 or head[:8] != b"\x89PNG\r\n\x1a\n" or head[12:16] != b"IHDR"
            or end != b"IEND\xaeB\x60\x82"):
        raise ValueError("incomplete PNG")
    case["pixels"] = list(struct.unpack(">II", head[16:]))
    if case["pixels"] != [math.floor(n * scale + 0.5) for n in size]:
        raise ValueError("unexpected PNG dimensions")


def execute(args):
    cases = {f"{s}-{size}-{theme}": dict(scene=s, size=size, theme=theme, status="pending")
             for s, size, theme in product(args.scenes, args.sizes, args.themes)}
    if not args.run:
        trees = Path("<private>") / "trees"
        for case in cases.values():
            for cmd in commands(args, trees, case["scene"], case["size"], case["theme"]):
                print(json.dumps(cmd))
        print(json.dumps(audit_command(args, trees)))
        return 0
    args.out.mkdir(parents=True, exist_ok=False)
    (args.out / "png").mkdir()
    manifest = dict(status="incomplete", scale=args.scale, settle=args.settle, cases=cases)
    status_file = args.out / "manifest.json"
    save(status_file, manifest)
    with isolated(args.data_env, args.unset) as (tmp, env):
        trees = tmp / "trees"
        trees.mkdir()
        for case in cases.values():
            case["status"] = "running"
            save(status_file, manifest)
            try:
                tree, snap = commands(args, trees, case["scene"], case["size"], case["theme"])
                for cmd in (tree, snap):
                    case["phase"] = cmd[1]
                    result = subprocess.run(cmd, env=env, timeout=args.timeout,
                                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
                    case["exit"] = result.returncode
                    if result.returncode:
                        raise ValueError(f"{cmd[1]} exited {result.returncode}")
                case["phase"] = "validate"
                validate(Path(tree[2]), Path(snap[2]), case, args.scale)
                case["status"] = "passed"
            except KeyboardInterrupt:
                case["status"] = manifest["status"] = "interrupted"
                raise
            except (OSError, ValueError, TypeError, subprocess.TimeoutExpired) as exc:
                case["status"] = manifest["status"] = "failed"
                case["error"] = str(exc)
                raise
            finally:
                save(status_file, manifest)
        result = subprocess.run(audit_command(args, trees), env=env, timeout=args.timeout,
                                stdout=subprocess.PIPE)
        report = json.loads(result.stdout)
        if (result.returncode not in (0, 1) or report.get("ok") is not (result.returncode == 0)
                or set(report.get("scenes", {})) != set(cases) or "groups" not in report):
            raise ValueError("missing cases or invalid Factory audit")
        for stem, scene in report["scenes"].items():
            scene.update(scene=cases[stem]["scene"], settle=args.settle)
        save(args.out / "audit.json", report)
    manifest.update(status="complete", findings=report["findings"])
    save(status_file, manifest)
    print(f"Captured {len(cases)} cases, {report['findings']} findings in {args.out}")
    return result.returncode


if __name__ == "__main__":
    try:
        sys.exit(execute(parse(sys.argv[1:])))
    except KeyboardInterrupt:
        sys.exit(130)
    except (OSError, ValueError, TypeError, subprocess.TimeoutExpired) as error:
        sys.exit(f"capture failed: {error}")

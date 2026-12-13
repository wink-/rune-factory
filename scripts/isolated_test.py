"""Give a reviewed test command private data directories for this invocation only."""
import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import re
import subprocess
import tempfile


def add_options(parser):
    parser.add_argument("--data-env", action="append", default=[], metavar="VAR",
                        help="also point this app-specific directory variable at a fresh folder")
    parser.add_argument("--unset", action="append", default=[], metavar="VAR",
                        help="remove an inherited variable from the child environment")


@contextmanager
def isolated(data_env=(), unset=()):
    """Redirect common user-data and temp roots. Does not sandbox code, devices or services."""
    names = ["LOCALAPPDATA", "APPDATA", "XDG_DATA_HOME", "XDG_STATE_HOME",
             "XDG_CONFIG_HOME", "XDG_CACHE_HOME", *data_env]
    for name in [*names, *unset]:
        if not re.fullmatch("[A-Za-z_][A-Za-z_0-9]*", name):
            raise ValueError(f"invalid environment variable {name}")
    with tempfile.TemporaryDirectory(prefix="rf-data-") as tmp:
        root = Path(tmp).resolve()
        env = os.environ.copy()
        for name in unset:
            env.pop(name, None)
        for name in names:
            directory = root / name
            directory.mkdir(exist_ok=True)
            env[name] = str(directory)
        env.update(TEMP=str(root), TMP=str(root), TMPDIR=str(root))
        yield root, env


def main():
    parser = argparse.ArgumentParser(description=__doc__, epilog="Review test code first. "
                                     "This does not isolate HOME, devices, services or the network.")
    add_options(parser)
    parser.add_argument("command", nargs=argparse.REMAINDER, help="-- PROGRAM [ARGS...]")
    args = parser.parse_args()
    if args.command[:1] != ["--"] or len(args.command) < 2:
        parser.error("supply -- followed by a reviewed test command")
    with isolated(args.data_env, args.unset) as (_, env):
        return subprocess.run(args.command[1:], env=env).returncode


if __name__ == "__main__":
    raise SystemExit(main())

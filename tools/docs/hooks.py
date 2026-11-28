"""Claude Code's hooks that keep the specs with the code (`.claude/settings.json`).

- `commit`, before a shell command: a command that runs `git commit` is refused while the specs have
  drifted from the code mechanically (`check.py`), with what drifted.
- `stop`, when Claude would end its turn: with code under `crates/` changed in the working tree and no
  spec under `docs/specs/` changed, it is asked once, for that set of changed files, to bring the spec
  the change touches up to date or say why none needs it. The set last asked about is kept in
  `.git/spec-reminder`.

Each reads the hook's JSON on stdin and exits 0 to let things be, 2 to refuse (the reason on stderr).
"""

import hashlib
import json
import re
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
sys.path.insert(0, str(Path(__file__).resolve().parent))
import check  # noqa: E402

ROOT = check.ROOT
# Which spec a crate's changes most likely touch.
SPEC_OF = {
    "quiet": "architecture.md, characters.md (character.rs, motion.rs), client.md (net.rs), look.md",
    "quiet-engine": "engine.md",
    "quiet-net": "network.md",
    "quiet-server": "server.md",
    "quiet-world": "look.md (the ground), server.md (the world both ends make)",
}


def commit(hook):
    command = hook.get("tool_input", {}).get("command", "")
    if not re.search(r"\bgit\b[^\n;&|]*\bcommit\b", command):
        return 0
    drifted = check.drift()
    if not drifted:
        return 0
    print(
        "The specs have drifted from the code; bring them up to date before committing "
        "(python -I tools/docs/check.py):",
        file=sys.stderr,
    )
    for line in drifted:
        print(f"- {line}", file=sys.stderr)
    return 2


def changed():
    """The working tree's changed and new files, against the last commit."""
    listing = subprocess.run(
        ["git", "status", "--porcelain", "--untracked-files=all"],
        cwd=ROOT,
        capture_output=True,
        text=True,
        check=True,
    ).stdout
    return sorted(line[3:].split(" -> ")[-1].strip('"') for line in listing.splitlines())


def stop(hook):
    if hook.get("stop_hook_active"):
        return 0
    files = changed()
    code = [f for f in files if f.startswith("crates/") and f.endswith((".rs", "Cargo.toml"))]
    specs = [f for f in files if f.startswith("docs/specs/")]
    if not code or specs:
        return 0
    stamp = ROOT / ".git" / "spec-reminder"
    key = hashlib.sha256("\n".join(code).encode()).hexdigest()
    if stamp.exists() and stamp.read_text(encoding="utf-8").strip() == key:
        return 0
    stamp.write_text(key, encoding="utf-8")
    crates = sorted({f.split("/")[1] for f in code})
    likely = "; ".join(f"{c}: {SPEC_OF.get(c, 'docs/specs/')}" for c in crates)
    print(
        f"Code under crates/ changed ({len(code)} files: {', '.join(crates)}) and no spec under "
        f"docs/specs/ did. The specs are the current truth: update the spec this change touches "
        f"(likely {likely}), or say why none needs it (tests only, no behaviour changed). "
        "This is asked once for this set of changed files.",
        file=sys.stderr,
    )
    return 2


if __name__ == "__main__":
    hook = json.loads(sys.stdin.read() or "{}")
    sys.exit({"commit": commit, "stop": stop}[sys.argv[1]](hook))

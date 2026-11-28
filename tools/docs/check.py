"""The specs against the code, mechanically: what can drift without anyone noticing.

- Every file format and protocol version a spec states as current is the code's.
- Every name of ours a spec gives in backticks (a `snake_case` name, a `path::to::it`) is in the code,
  and every `crates/...` path it gives exists.
- Every link from a spec, the plans or CLAUDE.md to a file in the repository leads to it, and every
  `#anchor` to a heading there.
- Every ADR not superseded is linked from a spec or CLAUDE.md, so that what it decided is found from
  the current truth; and CLAUDE.md's sources run to the last ADR.

What a sentence says the code does, no script can check: that is the change's own work, and the Stop
hook's reminder (`hooks.py`). Run from anywhere: `python -I tools/docs/check.py`; it prints what has
drifted and exits 1, or prints nothing and exits 0.
"""

import re
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SPECS = sorted((ROOT / "docs/specs").glob("*.md"))
LINKED_FROM = SPECS + sorted((ROOT / "docs/plans").glob("*.md")) + [ROOT / "CLAUDE.md"]

# The first number in parentheses that is not part of a word (`u32`): `(`u32`, now 12, since ...)`.
NUMBER = r"\([^)]*?(?<!\w)(\d+)"

# (where the code says it, the constant, [(the spec, how it states the current one)]). A file format or
# the wire protocol gets a row here the day its constant is written, so its spec cannot fall behind.
VERSIONS = [
    ("crates/quiet-net/src/wire.rs", "PROTOCOL_VERSION", [
        ("docs/specs/network.md", rf"`PROTOCOL_VERSION` {NUMBER}"),
    ]),
]

# Names in backticks that look like ours but are another's (a crate's, a format's).
NOT_OURS = set()


def read(path):
    return path.read_text(encoding="utf-8")


def versions(problems):
    for source, constant, statements in VERSIONS:
        found = re.search(rf"\b{constant}: u\d+ = (\d+);", read(ROOT / source))
        if not found:
            problems.append(f"{source}: no `{constant}` found to check the specs against")
            continue
        current = int(found.group(1))
        for spec, pattern in statements:
            stated = re.search(pattern, read(ROOT / spec))
            if not stated:
                problems.append(f"{spec}: no longer states {source}'s `{constant}` ({pattern})")
            elif int(stated.group(1)) != current:
                problems.append(
                    f"{spec}: says {source}'s `{constant}` is {stated.group(1)}; it is {current}"
                )


def names(problems):
    code = "\n".join(read(path) for path in (ROOT / "crates").rglob("*.rs"))
    words = set(re.findall(r"[A-Za-z_][A-Za-z0-9_]*", code))
    # The crates' own names, as code names them (`quiet_sim`).
    for manifest in (ROOT / "crates").glob("*/Cargo.toml"):
        named = re.search(r'^name = "([^"]+)"', read(manifest), re.M)
        if named:
            words.add(named.group(1).replace("-", "_"))
    for spec in SPECS:
        missing = set()
        for token in re.findall(r"`([^`\n]+)`", read(spec)):
            name = token.strip().rstrip(",.;:")
            if name.startswith("crates/"):
                path = re.split(r"[\s:#(]", name)[0].rstrip("/")
                if not any(ROOT.glob(path)):
                    missing.add(name)
            elif "::" in name and " " not in name:
                for path in re.findall(r"[A-Za-z_]\w*(?:::[A-Za-z_]\w*)+", name):
                    if not all(part in words for part in path.split("::")):
                        missing.add(name)
            elif re.fullmatch(r"[a-z][a-z0-9]*(?:_[a-z0-9]+)+", name):
                if name not in words and name not in NOT_OURS:
                    missing.add(name)
        for name in sorted(missing):
            problems.append(f"{rel(spec)}: `{name}` is not in the code")


def slug(heading):
    """A heading's anchor as GitHub makes it."""
    text = re.sub(r"`|\*\*|\*|_(?=\w)|(?<=\w)_", "", heading.strip().lower())
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", text)
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def anchors(path):
    found, seen = set(), {}
    in_code = False
    for line in read(path).splitlines():
        if line.startswith("```"):
            in_code = not in_code
        if in_code:
            continue
        heading = re.match(r"#{1,6} (.+)", line)
        if heading:
            base = slug(heading.group(1))
            count = seen.get(base, 0)
            seen[base] = count + 1
            found.add(base if count == 0 else f"{base}-{count}")
    return found


def links(problems):
    for doc in LINKED_FROM:
        text = read(doc)
        text = re.sub(r"```.*?```", "", text, flags=re.S)
        for target in re.findall(r"\]\(([^)\s]+)\)", text):
            if re.match(r"[a-z]+:", target):
                continue
            file, _, anchor = target.partition("#")
            path = (doc.parent / file).resolve() if file else doc
            if not path.exists():
                problems.append(f"{rel(doc)}: links to {target}, which is not there")
            elif anchor and path.suffix == ".md" and anchor not in anchors(path):
                problems.append(f"{rel(doc)}: links to {target}, a heading {rel(path)} has not")


def code_links(problems):
    """Every doc the code points at (`docs/specs/architecture.md#the-skeleton` in a comment) is there, with
    that heading."""
    for source in sorted((ROOT / "crates").rglob("*.rs")):
        for target in sorted(set(re.findall(r"docs/[\w/.-]+\.md(?:#[\w-]+)?", read(source)))):
            file, _, anchor = target.partition("#")
            path = ROOT / file
            if not path.exists():
                problems.append(f"{rel(source)}: points at {target}, which is not there")
            elif anchor and anchor not in anchors(path):
                problems.append(f"{rel(source)}: points at {target}, a heading {file} has not")


def adrs(problems):
    adrs = sorted((ROOT / "docs/adr").glob("[0-9][0-9][0-9][0-9]-*.md"))
    linked = set()
    for doc in SPECS + [ROOT / "CLAUDE.md"]:
        linked |= set(re.findall(r"adr/(\d{4})-", read(doc)))
    for adr in adrs:
        number = adr.name[:4]
        status = next(
            (line for line in read(adr).splitlines() if line.startswith("**Status:**")), ""
        )
        if number != "0000" and number not in linked and "Superseded" not in status:
            problems.append(f"{rel(adr)}: no spec nor CLAUDE.md links it")
    last = adrs[-1].name[:4] if adrs else "0000"
    stated = re.search(r"ADRs 0001–(\d{4})", read(ROOT / "CLAUDE.md"))
    if not stated or stated.group(1) != last:
        problems.append(f"CLAUDE.md: its sources should run to ADR {last}")


def rel(path):
    return path.relative_to(ROOT).as_posix()


def drift():
    """Everything that has drifted, a line each."""
    problems = []
    for check in (versions, names, links, code_links, adrs):
        check(problems)
    return problems


if __name__ == "__main__":
    found = drift()
    for problem in found:
        print(problem)
    sys.exit(1 if found else 0)

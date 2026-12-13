#!/usr/bin/env python3
"""Compare a pinned Salesforce parser and the native plugin. No source is uploaded."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import sys
import urllib.request
import zipfile
from collections import Counter
from itertools import product

ROOT = Path(__file__).resolve().parents[2]
WORK = ROOT / "target/jorje"
REV = "929e233fddfda74ce532eacfe2b6f465df37af40"
URL = (f"https://raw.githubusercontent.com/forcedotcom/salesforcedx-vscode/{REV}/"
       "packages/salesforcedx-vscode-apex/jars/apex-jorje-lsp.jar")
SHA = "4477f6c5e4c79bb7fe13e77cbcd77b25e0d4f5b730a7b4036b1031c274221d55"
JAR = WORK / "jorje.jar"


def build():
    WORK.mkdir(parents=True, exist_ok=True)
    if not JAR.exists():
        with urllib.request.urlopen(URL, timeout=90) as response:
            data = response.read()
        if hashlib.sha256(data).hexdigest() != SHA:
            sys.exit("Unexpected Jorje download checksum")
        JAR.write_bytes(data)
    if hashlib.sha256(JAR.read_bytes()).hexdigest() != SHA:
        sys.exit("Unexpected cached Jorje checksum")
    subprocess.run(["javac", "-proc:none", "-cp", JAR, "-d", WORK,
                    ROOT / "scripts/jorje/JorjeProbe.java"], check=True)
    subprocess.run(["cargo", "build", "--locked", "--example", "probe"], cwd=ROOT, check=True)


def run(cmd, requests):
    lines = "".join(json.dumps(pair) + "\n" for pair in requests)
    result = subprocess.run(cmd, input=lines, text=True, capture_output=True)
    if result.returncode:
        sys.exit(result.stderr)
    rows = [json.loads(line) for line in result.stdout.rstrip("\n").split("\n")]
    if len(rows) != len(requests):
        sys.exit(f"Expected {len(requests)} parser results, got {len(rows)}")
    return rows


def cases(args):
    if args.review:
        from review import cases as review_cases
        yield from review_cases(args.review)
        return
    if not args.paths and not args.library:
        for line in (ROOT / "scripts/jorje/cases.tsv").read_text().splitlines():
            if line and not line.startswith("#"):
                yield line.split("\t", 2)
    if args.library:
        with zipfile.ZipFile(JAR) as jar:
            for name in sorted(jar.namelist()):
                if name.startswith("StandardApexLibrary/") and name.endswith(".cls"):
                    yield name, "cls", jar.read(name).decode("utf-8-sig")
    for path in args.paths:
        for file in sorted(path.rglob("*")) if path.is_dir() else [path]:
            ext = file.suffix[1:].lower()
            if ext in {"cls", "trigger", "apex", "soql", "sosl"} and file.is_file():
                yield str(file), ext, file.read_bytes().decode("utf-8-sig")


def operators(java):
    ops = "?? || && | ^ & == != === !== <> < > <= >= << >> >>> + - * /".split()
    inputs = [("expression", f"a {a} b {b} c") for a, b in product(ops, repeat=2)]
    local = run([ROOT / "target/debug/examples/probe"], inputs)
    jorje = run(java, inputs)
    counts = Counter()
    for (_, expr), ts, j in zip(inputs, local, jorje):
        if j.startswith("INTERNAL:"):
            sys.exit(j)
        status = "unparsed" if "unparsed" in (ts, j) else "same" if ts == j else "different"
        counts[status] += 1
        print(json.dumps(dict(case=expr, status=status, jorje=j, plugin=ts)))
    print(dict(counts), file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    modes = parser.add_mutually_exclusive_group()
    modes.add_argument("--review", choices=["syntax", "names", "edges", "expanded", "boundaries"],
                       help="Run additional synthetic compatibility probes")
    modes.add_argument("--operators", action="store_true", help="Compare expression grouping")
    modes.add_argument("--library", action="store_true", help="Read stubs from the pinned JAR")
    modes.add_argument("--apexdoc", action="store_true", help="Show structured ApexDoc fields")
    parser.add_argument("paths", nargs="*", type=Path, help="Files or directories to compare")
    args = parser.parse_args()
    if args.paths and (args.operators or args.apexdoc or args.review):
        parser.error("File paths require a normal comparison")
    build()
    java = ["java", "-Xss8m", "-cp", f"{JAR}{os.pathsep}{WORK}", "JorjeProbe"]
    if args.apexdoc:
        doc = """/** Fetch {@link Account}.
 * @param name Key
 * @return Account
 * @throws QueryException None
 * @group Queries
 * @custom Extra
 */"""
        print(run(java, [("apexdoc", doc)])[0])
        return
    if args.operators:
        return operators(java)
    samples = list(cases(args))
    if not samples:
        sys.exit("No samples")
    inputs = [(ext, src) for _, ext, src in samples]
    local = run([ROOT / "target/debug/examples/probe"], inputs)
    formatted = [(ext, out["Ok"]) for (_, ext, _), (_, out) in zip(samples, local) if "Ok" in out]
    responses = run(java, inputs + formatted)
    after = iter(responses[len(inputs):])
    # A successful reparse alone cannot detect a change on the next format pass.
    second = iter(run([ROOT / "target/debug/examples/probe"], formatted)) if formatted else iter(())
    counts = Counter()
    for (name, ext, _), (accepted, fmt), error in zip(samples, local, responses):
        post = next(after) if "Ok" in fmt else None
        stable = "Ok" not in fmt or next(second)[1] == fmt
        if accepted is None or error.startswith("INTERNAL:") or (post or "").startswith("INTERNAL:"):
            status = "inconclusive"
        elif not stable:
            status = "unstable"
        elif accepted and post is None:
            status = "format-refused"
        elif not error and not accepted:
            status = "jorje-only"
        elif error and accepted:
            status = "plugin-only"
        elif error:
            status = "both-reject"
        elif post:
            status = "regression"
        else:
            status = "both-accept"
        counts[status] += 1
        print(json.dumps(dict(case=name, ext=ext, status=status, jorje=error,
                              plugin=fmt.get("Err", ""), jorje_after=post)))
    print(dict(counts), file=sys.stderr)
    if any(counts[k] for k in ("regression", "inconclusive", "format-refused", "unstable")):
        sys.exit(1)


if __name__ == "__main__":
    main()

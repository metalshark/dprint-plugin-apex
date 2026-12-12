#!/usr/bin/env python3
"""Find official Salesforce reference links without downloading guide contents."""

import argparse
import json
import sys
from urllib.error import URLError
from urllib.parse import urljoin
from urllib.request import urlopen

ROOT = "https://developer.salesforce.com/docs/"
GUIDES = ("apexcode", "apexref", "soql_sosl")


def topics(nodes, parents=()):
    for node in nodes:
        path = parents + (node["text"],)
        yield path, node["a_attr"]["href"]
        yield from topics(node.get("children", []), path)


def search(guide, words):
    atlas = f"atlas.en-us.{guide}.meta"
    with urlopen(ROOT + "get_document/" + atlas, timeout=30) as response:
        data = json.load(response)
    print(f"{data['doc_title']} — {data['version']['version_text']}", file=sys.stderr)
    count = 0
    for path, href in topics(data["toc"]):
        label = " > ".join(path)
        searchable = (label + " " + href).casefold()
        if all(word.casefold() in searchable for word in words):
            print(label, urljoin(f"{ROOT}{atlas}/{guide}/", href), sep="\n  ")
            count += 1
    print(f"{count} matching entries", file=sys.stderr)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("words", nargs="*", help="Match all terms in the topic path or URL")
    parser.add_argument("--guide", choices=GUIDES, help="Only fetch this table of contents")
    args = parser.parse_args()
    failed = False
    for guide in [args.guide] if args.guide else GUIDES:
        try:
            search(guide, args.words)
        except (URLError, TimeoutError, KeyError, ValueError) as exc:
            print(f"{guide}: {exc}", file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == "__main__":
    sys.exit(main())

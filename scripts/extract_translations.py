#!/usr/bin/env python3
"""Extract Ready OS tr("English source") strings into a JSON translation template."""

from __future__ import annotations

import argparse
import ast
import json
import re
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SOURCE_DIRS = (ROOT / "apps", ROOT / "crates")
TRANSLATION_CALL = re.compile(r'\btr\s*\(\s*("(?:\\.|[^"\\])*")\s*\)')


def extract_messages() -> list[str]:
    messages: set[str] = set()
    for source_dir in SOURCE_DIRS:
        for path in source_dir.rglob("*.rs"):
            if "target" in path.parts:
                continue
            content = path.read_text(encoding="utf-8")
            for literal in TRANSLATION_CALL.findall(content):
                try:
                    value = ast.literal_eval(literal)
                except (SyntaxError, ValueError):
                    continue
                if isinstance(value, str) and value:
                    messages.add(value)
    return sorted(messages)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--output",
        type=Path,
        default=ROOT / "translations" / "template.json",
        help="JSON file to create or update (default: translations/template.json)",
    )
    args = parser.parse_args()

    messages = extract_messages()
    args.output.parent.mkdir(parents=True, exist_ok=True)

    existing: dict[str, str] = {}
    if args.output.exists():
        try:
            loaded = json.loads(args.output.read_text(encoding="utf-8"))
            if isinstance(loaded, dict):
                existing = {
                    str(key): str(value)
                    for key, value in loaded.items()
                    if isinstance(key, str) and isinstance(value, str)
                }
        except json.JSONDecodeError:
            parser.error(f"{args.output} is not valid JSON")

    translated = {message: existing.get(message, "") for message in messages}
    args.output.write_text(
        json.dumps(translated, ensure_ascii=False, indent=2) + "\n",
        encoding="utf-8",
    )
    try:
        display_path = args.output.resolve().relative_to(ROOT.resolve())
    except ValueError:
        display_path = args.output.resolve()
    print(f"Extracted {len(messages)} source strings into {display_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

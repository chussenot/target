"""Check the front matter of Markdown files as MkDocs reads it, for scripts/check-docs.sh.

Reads `<file><TAB><key> <key> ...` lines on standard input and prints one line per problem.
The front matter must be a YAML mapping, and each key named must hold a non-empty plain string.
MkDocs drops a front matter it cannot parse without a word and prints it as the text of the
page: an unquoted `: ` inside a description is enough.
"""

import sys

import yaml

for line in sys.stdin:
    path, _, keys = line.rstrip("\n").partition("\t")
    with open(path, encoding="utf-8") as page:
        block = page.read().split("\n---\n", 1)[0].removeprefix("---\n")
    try:
        meta = yaml.safe_load(block)
    except yaml.YAMLError as error:
        mark = getattr(error, "problem_mark", None)
        where = f" at line {mark.line + 2}" if mark else ""
        reason = getattr(error, "problem", None) or "unreadable"
        print(f"{path}: front matter is not valid YAML{where} ({reason}); quote a value that holds ': '")
        continue
    if not isinstance(meta, dict):
        print(f"{path}: front matter is not a list of 'key: value' lines")
        continue
    for key in keys.split():
        value = meta.get(key)
        if value is None or value == "":
            print(f"{path}: front matter has no non-empty '{key}'")
        elif not isinstance(value, str) or not value.strip():
            print(f"{path}: front matter '{key}' is not a plain string; quote it")

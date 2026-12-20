#!/usr/bin/env python3
"""Write tests/fixtures/qwen4.json: dialogues and the ids Strata's own reference tokenizer makes of them.

Needs Strata's source (its terminal/tools/strata_tokenizer.py, which wants the `regex` package), the
tokenizer/ folder of a Qwen4 pack, and mnemovi-basalt-http's tests/fixtures/qwen4.json, which holds the
dialogues as Qwen's own encoder renders them:

    python3 scripts/fixtures.py /path/to/Strata /path/to/pack/tokenizer /path/to/qwen4.json > tests/fixtures/qwen4.json

Only the fixtures need it; the server and its tests do not.
"""
import json
import pathlib
import sys

strata, files, dialogues = map(pathlib.Path, sys.argv[1:4])
sys.path.insert(0, str(strata / "terminal/tools"))
from strata_tokenizer import Tokenizer  # noqa: E402

vocab = json.loads((files / "vocab.json").read_text(encoding="utf-8"))
tokenizer = Tokenizer(
    sorted(vocab, key=vocab.get),
    [line for line in (files / "merges.txt").read_text(encoding="utf-8").split("\n") if line],
    json.loads((files / "token_type.json").read_text()),
    pre=json.loads((files / "tokenizer.json").read_text())["pre"],
)
cases = []
for case in json.loads(dialogues.read_text(encoding="utf-8")):
    if any(part["type"] != "text" for m in case["messages"] if isinstance(m["content"], list) for part in m["content"]):
        continue  # a picture
    raw = case["text"].encode()
    plain, ids = {a for a, _ in case["plain"]}, []
    for start, end in zip([0, *case["cuts"]], [*case["cuts"], len(raw)]):
        text = raw[start:end].decode()
        # What is data is never a marker: only the plain rule, with no literal matched.
        ids += tokenizer._encode_plain(text) if start in plain else tokenizer.encode(text, parse_special=True)
    cases.append({"messages": case["messages"], "ids": ids})
print("[\n" + ",\n".join(json.dumps(case, ensure_ascii=False, separators=(",", ":")) for case in cases) + "\n]")

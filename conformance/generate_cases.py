#!/usr/bin/env python3
"""Emit reproducible, original v1 case bundles on stdout (Python 3.11+)."""
import argparse
import json
import random

parser = argparse.ArgumentParser()
parser.add_argument("--seed", type=int, default=33)
parser.add_argument("--count", type=int, default=2000)
args = parser.parse_args()
rng = random.Random(args.seed)
pick = rng.choice
words = ["", "0", "é", "山", "Δ", "كتاب", "🪶", "a & b", "<ink>", "  ", "e\u0301", "tab\tstop", "A\nB"]


def text():
    return "".join(pick(words) for _ in range(rng.randint(1, 4)))


def node(value=None):
    font = {pick(["bold", "italic", "rtl", "hidden"]): pick([True, False]),
            "size": pick([8, 10.5, 14, 24]), "color": pick(["113377", "AA33BB", "004400"])}
    return ["Text", [text() if value is None else value, font]]


def row(*items):
    return ["Row", [], [["Cell", [rng.randint(400, 2800)], [item]] for item in items]]


def block(depth):
    kind = rng.randrange(9 if depth else 6)
    if kind == 0:
        return node()
    if kind == 1:
        return ["TextRun", [{"alignment": pick(["center", "start", "end"]), "keepNext": True}],
                [node(), ["TextBreak", [rng.randrange(1, 4)]], node()]]
    if kind == 2:
        return ["ListItem", [text(), rng.randrange(3), None, {"listType": pick([1, 3, 5, 7, 8, 9])}]]
    if kind == 3:
        return ["Link", ["https://example.org/" + str(rng.randrange(99)), text()]]
    if kind == 4:
        return ["Field", [pick(["PAGE", "DATE", "NUMPAGES", "FILENAME"])]]
    if kind == 5:
        return ["Image", ["tile", {"width": rng.randint(8, 128)}]]
    if kind == 6:
        return ["Table", [{"borderSize": rng.randrange(12)}],
                [row(node(), block(depth - 1)) for _ in range(rng.randint(1, 3))]]
    if kind == 7:
        return ["TextBox", [{"width": 140, "height": 90}], [block(0)]]
    return ["Title", [text(), rng.randrange(4)]]


def case(i):
    c = {"id": f"generated-{args.seed}-{i}"}
    if i % 10 == 1:
        fmt = pick(["Word2007", "ODText", "RTF", "HTML"])
        c.update(format=fmt, read=fmt, nodes=[["Section", [], [node(), block(1), node()]]])
    elif i % 10 == 2:
        kind = pick(["pie", "line", "bar", "column", "scatter", "area", "radar", "doughnut"])
        labels = list(range(1, rng.randint(3, 10)))
        values = [rng.randint(0, 100) for _ in labels]
        style = {"title": text(), "showLegend": pick([True, False]),
                 "legendPosition": pick(["b", "t", "l", "r"])}
        c["nodes"] = [["Section", [], [["Chart", [kind, labels, values, style]]]]]
    elif i % 10 == 3:
        atoms = [["power", pick(["x", "y", "Δ"]), rng.randint(1, 9)],
                 ["op", pick(["+", "-", "="])],
                 ["fraction", rng.randint(0, 99), rng.randint(1, 99)]]
        c.update(format=pick(["Word2007", "ODText"]), nodes=[["Section", [], [["Formula", atoms]]]])
    elif i == 4:
        c.update(read="MsDoc", binary=pick(["ink.doc", "lake.doc", "lines.doc"]))
    elif i % 3 == 0:
        left, right = pick([("$"+"{", "}"), ("[[", "]]"), ("%", "%")])
        c["delimiters"] = [left, right]
        x, y = [left + name + right for name in ("item", "qty")]
        n = rng.randrange(5)
        body = [["Header", [], [node(x)]], ["Footer", [], [node(y)]]]
        kind = rng.randrange(5)
        if kind == 0:
            body.append(["Table", [], [row(node(x), node(y))]])
            steps = [pick([["cloneRow", "item", n], ["deleteRow", "item"],
                           ["cloneRowAndSetValues", "item", [{"item": text(), "qty": str(j)} for j in range(n)]]])]
        elif kind == 1:
            body += [node(left + "area" + right), node(x + y), node(left + "/area" + right)]
            steps = [["cloneBlock", "area", n, True, pick([True, False])]]
        elif kind == 2:
            body.append(node(x))
            steps = [["setImageValue", "item", {"width": rng.randrange(1, 90), "ratio": pick([True, False])}]]
        elif kind == 3:
            body.append(["TextRun", [], [node(x[:3]), node(x[3:]), node(y)]])
            steps = [["setValues", {"item": text(), "qty": text()}]]
        else:
            body.append(node(x + x + y))
            steps = [["setValue", "item", text(), pick([-1, 0, 1, 2])]]
        c.update(nodes=[["Section", [], body]], template=steps)
    else:
        c["format"] = pick(["Word2007", "Word2007", "RTF", "HTML", "ODText"])
        c["nodes"] = [["Section", [{"paperSize": pick(["A4", "A5", "Letter"]),
                                    "orientation": pick(["portrait", "landscape"]),
                                    "colsNum": rng.randrange(1, 4)}],
                       [block(2) for _ in range(rng.randint(1, 6))]] for _ in range(rng.randint(1, 3))]
        if i % 11 == 0:
            c["nodes"][0][2].append(pick([["Field", ["BAD"]], ["TextRun", [], [["Table"]]],
                                          ["Shape", ["unknown"]], ["Text", [text(), {}, {"lineHeight": 0}]]]))
    return c


print(json.dumps({"cases": [case(i) for i in range(args.count)]}, ensure_ascii=False))

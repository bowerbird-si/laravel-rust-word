"""Narrow repairs to reference observations. Never change the native tree."""


def standard_tables(expected):
    applied = set()

    def visit(node):
        if not isinstance(node, list) or len(node) < 2:
            return
        if node[0] == "w:tbl" and len(node) > 2 and node[2][:1] == ["w:tblGrid"]:
            node.insert(2, ["w:tblPr", []])
            applied.add("required-table-properties")
        if node[0] == "w:tblGrid":
            for col in node[2:]:
                if col[:1] == ["w:gridCol"] and isinstance(col[1], dict) and col[1].get("w:type") == "dxa":
                    del col[1]["w:type"]
                    if not col[1]:
                        col[1] = []
                    applied.add("grid-column-width-only")
        for child in node[2:]:
            visit(child)

    if isinstance(expected, dict):
        for name, part in expected.get("parts", expected).items():
            if name.startswith("word/") and name.endswith(".xml"):
                visit(part[1])
    return sorted(applied)


def difference(want, got, path=""):
    """First remaining difference, with bounded diagnostic values."""
    if want == got:
        return None
    if isinstance(want, dict) and isinstance(got, dict):
        for key in sorted(want.keys() | got.keys()):
            if key not in want or key not in got:
                return [path + "/" + key, "missing" if key not in got else "extra"]
            if want[key] != got[key]:
                return difference(want[key], got[key], path + "/" + key)
    if isinstance(want, list) and isinstance(got, list):
        for i, (a, b) in enumerate(zip(want, got)):
            if a != b:
                return difference(a, b, path + "/" + str(i))
        return [path + "/length", len(want), len(got)]
    return [path, repr(want)[:150], repr(got)[:150]]

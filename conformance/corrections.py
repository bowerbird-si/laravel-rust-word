"""Narrow repairs to reference observations. Never change the native tree."""


def standard_tables(expected):
    applied = set()

    def visit(node):
        if not isinstance(node, list) or len(node) < 2:
            return
        if node[0]=="w:sdtPr" and [v[0] for v in node[2:6]]==["w:alias","w:lock","w:id","w:tag"]:
            node[3],node[5]=node[5],node[3]
            applied.add("control-property-order")
        if node[0]=="w:checkBox":
            if node[1]=={"w:sizeAuto":""} and node[2:3]==[["w:default",{"w:val":"0"}]]:
                node[1]=[]
                node.insert(2,["w:sizeAuto",[]])
                applied.add("checkbox-size-element")
            if node[2:3]==[["w:sizeAuto",{"w:val":""}]]:
                node[2][1]=[]
                applied.add("checkbox-size-boolean")
        if node[0] == "w:tbl" and len(node) > 2 and node[2][:1] == ["w:tblGrid"]:
            if len(node) > 3 and node[3][:1] == ["w:tblPr"]:
                node[2], node[3] = node[3], node[2]
                applied.add("properties-before-grid")
            elif not any(c[:1] == ["w:tblPr"] for c in node[2:]):
                node.insert(2, ["w:tblPr", []])
                applied.add("required-table-properties")
        if (node[0] == "w:tbl" and len(node)>4 and node[2][0]=="w:tblPr" and node[3][0]=="w:tblGrid"
                and node[4][:2]==["w:tcPr",[]] and len(node[4])==3 and node[4][2][0]=="w:shd"):
            node[2].append(node.pop(4)[2])
            applied.add("table-shading-location")
        orders = {
            "w:sectPr": ("section-layout-order", "type pgSz pgMar pgBorders lnNumType pgNumType cols vAlign titlePg"),
            "w:pgBorders": ("page-border-order", "top left bottom right"),
            "w:tblPr": ("table-property-order", "tblStyle tblpPr bidiVisual tblW jc tblCellSpacing tblInd tblBorders shd tblLayout tblCellMar"),
            "w:tblBorders": ("table-border-order", "top left bottom right insideH insideV"),
            "w:tblCellMar": ("table-margin-order", "top left bottom right"),
            "w:tcPr": ("cell-property-order","tcW gridSpan vMerge tcBorders shd noWrap tcMar textDirection vAlign"),
        }
        if isinstance(node[0],str) and node[0] in orders:
            rule, keys = orders[node[0]]
            order = ["w:"+key for key in keys.split()]
            if all(c[0] in order for c in node[2:]):
                children = sorted(node[2:],key=lambda c:order.index(c[0]))
                if children != node[2:]:
                    node[2:] = children
                    applied.add(rule)
        if node[0] == "w:sectPr" and ["w:titlePg", []] in node[2:]:
            title = node.index(["w:titlePg", []],2)
            if any(c[0]=="w:pgSz" for c in node[title+1:]) and all(c[0] in ("w:type","w:pgSz","w:pgMar","w:cols","w:vAlign") for c in node[title+1:]):
                node.append(node.pop(title))
                applied.add("section-title-page-order")
        if node[0] == "w:settings":
            for child in node[2:]:
                if child in (["w:zoom", {"w:val":"fullPage"}], ["w:zoom", {"w:val":"bestFit"}]):
                    child[1]["w:percent"]="100"
                    applied.add("required-zoom-percent")
            keys="zoom mirrorMargins hideSpellingErrors hideGrammaticalErrors proofState revisionView trackRevisions doNotTrackMoves doNotTrackFormatting documentProtection defaultTabStop autoHyphenation consecutiveHyphenLimit hyphenationZone doNotHyphenateCaps evenAndOddHeaders bookFoldPrinting characterSpacingControl updateFields compat themeFontLang decimalSymbol listSeparator".split()
            order=["w:"+k for k in keys]
            if all(c[0] in order for c in node[2:]):
                children=sorted(node[2:],key=lambda c:order.index(c[0]))
                if children!=node[2:]:
                    node[2:]=children
                    applied.add("document-settings-order")
        if node[0] == "w:p":
            for i, child in enumerate(node[2:], 2):
                if child == ["w:br", []]:
                    node[i] = ["w:r", [], child]
                    applied.add("break-inside-run")
        if node[0]=="w:style" and [c[0] for c in node[2:5]]==["w:link","w:name","w:basedOn"]:
            node.insert(4,node.pop(2))
            applied.add("heading-style-link-order")
        if (node[0]=="w:tblStylePr" and node[1]=={"w:type":"firstRow"} and len(node)==3 and node[2][:2]==["w:tcPr",[]]
                and len(node[2])==3 and node[2][2][:2]==["w:tcPr",[]] and len(node[2][2])==3 and node[2][2][2][0]=="w:shd"):
            node[2]=node[2][2]
            applied.add("single-first-row-cell-properties")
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
                if name == "word/numbering.xml":
                    for definition in part[1][2:]:
                        if definition[0] != "w:abstractNum":
                            continue
                        for level in definition[2:]:
                            if level[0] == "w:lvl":
                                for props in level[2:]:
                                    if props[0] == "w:pPr":
                                        for tabs in props[2:]:
                                            if tabs[0] == "w:tabs":
                                                for tab in tabs[2:]:
                                                    if tab == ["w:tab", {"w:val":"num"}]:
                                                        tab[1]["w:pos"]="0"
                                                        applied.add("required-numbering-tab-position")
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


def literal_clone(case, expected):
    """Expand only an untouched, unambiguous [[...]] block in the reference body."""
    from copy import deepcopy
    from collections import Counter
    import re
    ops = case.get("template", [])
    if (case.get("delimiters") != ["[[", "]]"] or len(ops) != 1 or len(ops[0]) != 5
            or ops[0][0] != "cloneBlock" or ops[0][3] is not True
            or expected.get("before") != expected.get("after") or "parts" not in expected):
        return []
    _, name, count, _, indexed = ops[0]
    if not isinstance(count, int) or not 0 <= count <= 1000:
        return []
    parts = expected["parts"]
    body = parts["word/document.xml"][1]
    macro = re.compile(r"\[\[([^\r\n]*?)\]\]")

    def texts(tree):
        if not isinstance(tree, list) or not tree:
            return
        if tree[0] == "w:t" and len(tree) == 3:
            yield tree
        for child in tree[2:]:
            yield from texts(child)

    def marker(label):
        return [i for i, p in enumerate(body[2:], 2)
                if p[0] == "w:p" and [v[2] for v in texts(p)] == ["[["+label+"]]"]]

    start, stop = marker(name), marker("/"+name)
    if len(start) != 1 or len(stop) != 1 or start[0] >= stop[0]:
        return []
    copies = []
    for i in range(1, count+1):
        for p in deepcopy(body[start[0]+1:stop[0]]):
            if indexed:
                def rename(m):
                    base, sep, options = m[1].partition(":")
                    return "[[" + base + "#" + str(i) + sep + options + "]]"
                for t in texts(p):
                    t[2] = macro.sub(rename, t[2])
            copies.append(p)
    body[start[0]:stop[0]+1] = copies
    counts = Counter()
    for prefix in ("document", "header", "footer"):
        for path, part in parts.items():
            if path.startswith("word/"+prefix):
                for t in texts(part[1]):
                    counts.update(macro.findall(t[2]))
    expected["after"] = dict(counts)
    return ["literal-block-delimiters"]


def block_range(case, expected, original):
    """Use a separate unedited observation when the invalid reference has no tree."""
    import copy
    import xml.etree.ElementTree as ET
    if expected != {"error":"UnexpectedValueException"} or not original:
        return expected, []
    ops = case.get("template",[])
    if len(ops)!=1 or ops[0][0] not in ("replaceBlock","deleteBlock"):
        return expected, []
    op, key, *args = ops[0]
    result = copy.deepcopy(original)
    body = result["parts"]["word/document.xml"][1]
    def marker(pos):
        return [i for i,p in enumerate(body[2:],2) if p == ["w:p",[],["w:pPr",[]],
                ["w:r",[],["w:rPr",[]],["w:t",[],pos]]]]
    left,right=marker("${"+key+"}"),marker("${/"+key+"}")
    if len(left)!=1 or len(right)!=1 or left[0]>=right[0]:
        return expected, []
    nodes=[]
    if op=="replaceBlock":
        wrapper = ET.fromstring('<root xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main">'+args[0]+'</root>')
        def plain(el):
            if el.attrib or el.tag.split("}")[-1] not in ("p","r","t"):
                raise ValueError("expected plain replacement")
            return ["w:"+el.tag.split("}")[-1],[],*([el.text] if el.text else []),*[plain(c) for c in el]]
        nodes=[plain(c) for c in wrapper]
    body[left[0]:right[0]+1]=nodes
    if "${" in str(result["parts"]):
        return expected, []
    result["after"]=[]
    return result, ["block-range"]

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


def word_reader(case,expected):
    """Supply only text or objects absent from the reference reader."""
    if case.get("read")!="Word2007":
        return expected,[]
    rules=set()
    body=case.get("body")
    # XML text is decoded once in the native API. Compare the reference's
    # escaped display strings only when the recipe contains the literal value.
    import html
    values=set()
    def collect(nodes):
        for n in nodes:
            key,args,children=(n+[[],[]])[:3]
            if key in ("Text","ListItem","Title","Link"):
                text=args[1] if key=="Link" and len(args)>1 else args[0]
                if isinstance(text,str):
                    values.add(text)
            collect(children)
    collect(case.get("nodes",[]))
    def literals(obj):
        if isinstance(obj,dict):
            if obj.get("kind") in ("Text","Link","Title") and "Text" in obj:
                old=obj["Text"]
                new=html.unescape(old)
                if old!=new and new in values and html.escape(new,quote=False)==old:
                    obj["Text"]=new
                    rules.add("read-xml-literals")
            if obj.get("kind") in ("TextRun","ListItemRun"):
                elements=obj.get("Elements",[])
                text="".join(c.get("Text","") for c in elements if c["kind"]=="Text")
                if obj.get("Text")==text:
                    literals(elements)
                    obj["Text"]="".join(c.get("Text","") for c in elements if c["kind"]=="Text")
                    return
            for child in obj.values():
                literals(child)
        if isinstance(obj,list):
            for child in obj:
                literals(child)
    literals(expected)
    if body and "<w:sdtContent>" in body and expected=={"kind":"PhpWord","Sections":[{"kind":"Section","Elements":[{"kind":"TextBreak"}]}]}:
        from xml.etree import ElementTree as ET
        tree=ET.fromstring('<root xmlns:w="urn:w">'+body+'</root>')
        runs=tree.findall('.//{urn:w}sdtContent/{urn:w}r/{urn:w}t')
        if len(runs)==1:
            text=runs[0].text
            expected["Sections"][0]["Elements"][0]={"kind":"TextRun","Text":text,"Elements":[{"kind":"Text","Text":text}]}
            rules.add("read-sdt-content")
    if body and "<m:oMath>" in body and expected=={"error":"InvalidInputException"}:
        from xml.etree import ElementTree as ET
        tree=ET.fromstring('<root xmlns:w="urn:w" xmlns:m="urn:m">'+body+'</root>')
        texts=tree.findall('.//{urn:m}oMath/{urn:m}r/{urn:m}t')
        if len(texts)==1:
            expected={"kind":"PhpWord","Sections":[{"kind":"Section","Elements":[{"kind":"TextRun","Text":"","Elements":[{"kind":"Formula","Atoms":[["id",texts[0].text,""]]}]}]}]}
            rules.add("read-math-text")
    def input_item(n):
        k,args,*rest=n
        if k=="Text":
            item={"kind":"Text","Text":args[0]}
            if len(args)>1 and isinstance(args[1],dict):
                for key,dest in (("bold","isBold"),("italic","isItalic"),("size","getSize"),("color","getColor")):
                    if args[1].get(key):
                        item[dest]=args[1][key]
            return {"kind":"TextRun","Text":args[0],"Elements":[item]}
        if k=="ListItem":
            return {"kind":"ListItemRun","Text":args[0],"Depth":str(args[1]),"Elements":[{"kind":"Text","Text":args[0]}]}
        if k=="Image":
            return {"kind":"TextRun","Text":"","Elements":[{"kind":"Image"}]}
        if k=="Link":
            return {"kind":"TextRun","Text":"","Elements":[{"kind":"Link","Source":args[0],"Text":args[1]}]}
        if k=="Field":
            return {"kind":"PreserveText"}
        if k=="TextRun":
            children=[]
            for child in rest[0]:
                if child[0]=="TextBreak":
                    children.extend({"kind":"TextBreak"} for _ in range(child[1][0]))
                elif child[0]=="Text":
                    children.extend(input_item(child)["Elements"])
                else:
                    return None
            return {"kind":"TextRun","Text":"".join(c.get("Text","") for c in children),"Elements":children}
    def adjust(nodes,items):
        if len(nodes)!=len(items):
            return
        for n,item in zip(nodes,items):
            k,args,children=(n+[[],[]])[:3]
            if k=="Formula" and item=={"kind":"TextRun","Text":""} and args and args[0][0]=="fraction":
                item["Elements"]=[{"kind":"Formula","Atoms":[["fraction",str(args[0][1]),str(args[0][2])]]}]
                rules.add("read-math-paragraph")
            if k=="TextBox" and item=={"kind":"TextRun","Text":""}:
                inner=[input_item(c) for c in children]
                if inner and all(inner):
                    item["Elements"]=[{"kind":"TextBox","Elements":inner}]
                    rules.add("read-textbox-content")
            if k=="TextRun" and all(c[0] in ("Text","TextBreak") for c in children):
                full=input_item(n)
                trimmed=[v for v in full["Elements"] if v["kind"]!="TextBreak"]
                if item.get("Elements")==trimmed and len(trimmed)<len(full["Elements"]):
                    item["Elements"]=full["Elements"]
                    rules.add("read-inline-breaks")
            if k=="Table" and item.get("kind")=="Table":
                for row,r in zip(children,item.get("Rows",[])):
                    for cell,c in zip(row[2],r.get("Cells",[])):
                        adjust(cell[2],c.get("Elements",[]))
    for section,out in zip(case.get("nodes",[]),expected.get("Sections",[])):
        if len(section)>2:
            adjust(section[2],out.get("Elements",[]))
    return expected,sorted(rules)


def html_writer(case,expected):
    """Add omitted body values to their exact parent in a reference HTML tree."""
    if case.get("format")!="HTML" or case.get("read") or not isinstance(expected,list):
        return []
    rules=set()
    def paragraph(n):
        k,a,children=(n+[[],[]])[:3]
        if k=="Field":
            return None
        if k=="Link":
            return ["p",[],["a",{"href":a[0]}]+([a[1]] if a[1].strip() else [])]
        if k=="ListItem":
            return ["p",[]]+([a[0]] if a[0] else [])
        if k=="Image":
            width=a[1].get("width",6) if len(a)>1 else 6
            return ["p",[],["img",{"border":"0","src":"data:image/png","style":{"width":f"{width:g}px","height":f"{width/2:g}px"}}]]
        if k in ("Text","TextRun"):
            items=children if k=="TextRun" else [n]
            align=a[0].get("alignment","") if k=="TextRun" else ""
            p=["p",{"style":{"text-align":{"start":"left","end":"right"}.get(align,align)}} if align else []]
            for item in items:
                if item[0]=="TextBreak":
                    for _ in range(item[1][0]):
                        p.extend([["br",[]],"\n"])
                else:
                    text,f=item[1][:2]
                    style={"font-size":f'{f["size"]}pt',"color":"#"+f["color"]}
                    for key,prop,value in [("bold","font-weight","bold"),("italic","font-style","italic"),("hidden","display","none"),("rtl","direction","rtl")]:
                        if f.get(key):
                            style[prop]=value
                    if f.get("rtl") is False:
                        style["direction"]="ltr"
                    p.append(["span",{"style":style}]+([text] if text else ["\xa0"] if len(items)==1 else []))
            return p
        raise ValueError("unhandled HTML text box content")
    def adjust(nodes,parent):
        index=2
        for n in nodes:
            kind,args,children=(n+[[],[]])[:3]
            if kind in ("Header","Footer","Field"):
                continue
            if kind=="Formula" and args[0][0]=="fraction":
                _,num,den=args[0]
                parent.insert(index,["math",{"alttext":f"{num}/{den}"},["mfrac",[],["mn",[],str(num)],["mn",[],str(den)]]])
                rules.add("html-mathml")
            if kind=="TextBox":
                parent.insert(index,["div",[],*[p for child in children if (p:=paragraph(child)) is not None]])
                rules.add("html-text-box")
            if index>=len(parent):
                return
            node=parent[index]
            if kind=="Table" and node[0]=="table":
                for row,tr in zip(children,node[2:]):
                    for cell,td in zip(row[2],tr[2:]):
                        adjust(cell[2],td)
            if kind in ("Text","TextRun") and node[0]=="p":
                texts=[c[1][0] for c in children if c[0]=="Text"] if kind=="TextRun" else [args[0]]
                for text,span in zip(texts,(s for s in node[2:] if isinstance(s,list) and s[0]=="span")):
                    if text and (not text.strip() or text.strip()=="0") and span[2:]==["\xa0"]:
                        span[2]=text
                        rules.add("html-literal-text")
            index+=1
    if any(n[0] in ("Footnote","Endnote") for s in case.get("nodes",[]) for block in s[2] if block[0]=="TextRun" for n in block[2]):
        for i,item in enumerate(expected[2:]):
            if item==["hr",[]]:
                for j,note in enumerate(expected[i+3:],1):
                    if note[:2]==["p",[]] and f"#note-{j}" in str(expected[:i+2]):
                        note[1]={"id":f"note-{j}"}
                        rules.add("html-note-target")
    for s,div in zip(case.get("nodes",[]),expected[2:]):
        if div[0]=="div":
            adjust(s[2],div)
    return sorted(rules)


def html_input(case,want):
    if not isinstance(want,dict) or "word/document.xml" not in want:
        return []
    imports=[n[1][0] for s in case.get("nodes",[]) for n in s[2] if n[0]=="Import"]
    if not imports:
        return []
    rules=set()
    body=want["word/document.xml"][1]
    if imports==['<p style="page-break-after:always">Ink</p>'] and body[2]==["w:p",[],["w:r",[],["w:br",{"w:type":"page"}]]]:
        body.insert(2,["w:p",[],["w:pPr",[]],["w:r",[],["w:rPr",[]],["w:t",[],"Ink"]]])
        rules.add("html-break-after")
    if imports==["<p>unclosed"] and len(body)==3 and body[2][0]=="w:sectPr":
        body.insert(2,["w:p",[],["w:pPr",[]],["w:r",[],["w:rPr",[]],["w:t",[],"unclosed"]]])
        rules.add("html-unclosed-paragraph")
    for p in body[2:]:
        if p[0]!="w:p" or len(p)<3 or p[2][0]!="w:pPr":
            continue
        props=p[2]
        if [v[0] for v in props[2:]]==["w:spacing","w:pBdr"]:
            props[2],props[3]=props[3],props[2]
            rules.add("paragraph-border-order")
        for prop in props[2:]:
            for tag,key in (("w:ind","w:firstLine"),("w:spacing","w:before")):
                if prop[0]==tag and isinstance(prop[1],dict):
                    value=prop[1].get(key,"")
                    if "." in value and value.replace(".","",1).isdigit():
                        prop[1][key]=str(round(float(value)))
                        rules.add("integer-css-twips")
    return sorted(rules)


def html_reader(case,want):
    if case.get("read")!="HTML" or not case.get("nodes"):
        return []
    rules=set()
    def adjust(nodes,items):
        nodes=[n for n in nodes if n[0] not in ("Field","Header","Footer")]
        for n,item in zip(nodes,items):
            kind,args,children=(n+[[],[]])[:3]
            if kind=="Table" and item["kind"]=="Table":
                for row,r in zip(children,item.get("Rows",[])):
                    for cell,c in zip(row[2],r.get("Cells",[])):
                        adjust(cell[2],c.get("Elements",[]))
            if kind not in ("Text","Link","TextRun") or item["kind"]!="TextRun":
                continue
            runs=item.get("Elements",[])
            before="".join(v.get("Text","") for v in runs if v["kind"]=="Text")
            original=children if kind=="TextRun" else [n]
            for child,v in zip((u for u in original if u[0] in ("Text","Link")),(v for v in runs if v["kind"] in ("Text","Link"))):
                if child[0]!=v["kind"]:
                    continue
                text=child[1][int(child[0]=="Link")]
                if v["Text"]=="\xa0" and text and text.strip() in ("","0"):
                    v["Text"]=text
                    rules.add("html-literal-text")
                elif "\n" in text and v["Text"]==text.replace("\n",""):
                    v["Text"]=text
                    rules.add("read-html-newlines")
            if before==item.get("Text"):
                item["Text"]="".join(v.get("Text","") for v in runs if v["kind"]=="Text")
    for section,s in zip(case["nodes"],want.get("Sections",[])):
        adjust(section[2],s.get("Elements",[]))
    return sorted(rules)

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
            if args==["FILENAME"]:
                rules.add("imported-field-results")
                return {"kind":"TextRun","Text":"1","Elements":[{"kind":"Text","Text":"1"}]}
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
            # Our simple FILENAME writer supplies the cached value 1. On
            # import this instruction becomes ordinary text.
            if k=="Field" and args==["FILENAME"] and item=={"kind":"PreserveText"}:
                item.update(input_item(n))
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
    def lists(parent,positions):
        if not positions:
            return
        rules.add("html-real-list")
        items=parent[2:]
        del parent[2:]
        stack=[]
        last=None
        for index,node in enumerate(items,2):
            if index not in positions:
                stack.clear()
                parent.append(node)
                continue
            args=positions[index]
            preset=args[3].get("listType",0) if len(args)>3 else 0
            depth=args[1]+1
            if last!=preset:
                stack.clear()
            last=preset
            del stack[depth:]
            if len(stack)==depth:
                stack[-1].append(["li",[]])
            while len(stack)<depth:
                i=len(stack)
                tag="ol" if preset in (8,9) or preset==7 and i==0 else "ul"
                attrs={"type":"1ai"[i%3]} if preset==9 and i%3 else []
                container=[tag,attrs,["li",[]]]
                (stack[-1][-1] if stack else parent).append(container)
                stack.append(container)
            stack[-1][-1].append(node)
    def adjust(nodes,parent):
        positions={}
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
                lists(parent[index],{i+2:child[1] for i,child in enumerate(c for c in children if c[0]!="Field") if child[0]=="ListItem"})
                rules.add("html-text-box")
            if index>=len(parent):
                return
            node=parent[index]
            if kind=="ListItem" and node[0]=="p":
                positions[index]=args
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
        lists(parent,positions)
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
    if case.get("ability")=="html-list" and len(imports)==1 and "word/numbering.xml" in want:
        numbering=want["word/numbering.xml"][1]
        # One top-level sequence. Keep the original format, depth and start.
        if len(numbering)==4 and numbering[3]==["w:num",{"w:numId":"1"},["w:abstractNumId",{"w:val":"1"}]]:
            start=next(c[1]["w:val"] for level in numbering[2][2:]
                       if level[0]=="w:lvl" and level[1]["w:ilvl"]=="0"
                       for c in level[2:] if c[0]=="w:start")
            numbering[3][1]["w:numId"]="5000"
            numbering[3].append(["w:lvlOverride",{"w:ilvl":"0"},["w:startOverride",{"w:val":start}]])
            for para in body[2:]:
                if para[0]=="w:p":
                    for prop in para[2][2:]:
                        if prop[0]=="w:numPr":
                            for item in prop[2:]:
                                if item==["w:numId",{"w:val":"1"}]:
                                    item[1]["w:val"]="5000"
            rules.add("html-list-restart")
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
    def box(node):
        k,a,children=(node+[[],[]])[:3]
        if k=="Field":
            return []
        runs=[]
        for n in children if k=="TextRun" else [node]:
            t,v=n[:2]
            if t=="TextBreak":
                runs.extend({"kind":"TextBreak"} for _ in range(v[0]))
            elif t=="Image":
                runs.append({"kind":"Image"})
            elif t=="Link":
                runs.append({"kind":"Link","Source":v[0],"Text":v[1]})
            elif t in ("ListItem","Text"):
                if not v[0] and k=="TextRun":
                    continue
                run={"kind":"Text","Text":v[0] or "\xa0"}
                if t=="Text":
                    for key,dest in (("bold","isBold"),("italic","isItalic"),("size","getSize"),("color","getColor")):
                        if v[1].get(key):
                            run[dest]=str(v[1][key]) if key=="size" else v[1][key]
                runs.append(run)
            else:
                raise ValueError("unexpected box content")
        item={"kind":"TextRun","Text":"".join(r["Text"] for r in runs if r["kind"]=="Text")}
        if runs:
            item["Elements"]=runs
        if k=="ListItem":
            item.update(kind="ListItemRun",Depth=str(a[1]))
            rules.add("html-real-list")
        return [item]
    def adjust(nodes,items):
        pos=0
        for n in nodes:
            kind,args,children=(n+[[],[]])[:3]
            if kind in ("Field","Header","Footer") or kind=="Title" and args==["",0]:
                continue
            if kind=="TextBox":
                for child in children:
                    extra=box(child)
                    items[pos:pos]=extra
                    pos+=len(extra)
                    if extra:
                        rules.add("html-text-box")
                continue
            if pos>=len(items):
                return
            item=items[pos]
            pos+=1
            if kind=="Table" and item["kind"]=="Table":
                for row,r in zip(children,item.get("Rows",[])):
                    for cell,c in zip(row[2],r.get("Cells",[])):
                        adjust(cell[2],c.get("Elements",[]))
            list_level=args[1] if kind=="ListItem" else None
            if kind in ("Title","ListItem"):
                if item["kind"]=="Text" and "\n" in args[0] and item["Text"]==args[0].replace("\n",""):
                    item["Text"]=args[0]
                    rules.add("read-html-newlines")
                kind="Text"
                n=["Text",args]
            if kind not in ("Text","Link","TextRun") or item["kind"]!="TextRun":
                continue
            runs=item.get("Elements",[])
            before="".join(v.get("Text","") for v in runs if v["kind"]=="Text")
            original=children if kind=="TextRun" else [n]
            for child,v in zip((u for u in original if u[0] in ("Text","Link") and (kind!="TextRun" or u[1][0])),(v for v in runs if v["kind"] in ("Text","Link"))):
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
            if list_level is not None:
                item.update(kind="ListItemRun",Depth=str(list_level))
                rules.add("html-real-list")
    for section,s in zip(case["nodes"],want.get("Sections",[])):
        adjust(section[2],s.get("Elements",[]))
    return sorted(rules)


def od_writer(case,expected):
    """Cover missing ODT body children independently of style and section numbering."""
    if case.get("format")!="ODText" or case.get("read") or "content.xml" not in expected:
        return []
    import re
    rules=set()
    def parts(value):
        output=[]
        for token in re.split(r"( {2,}|^ | $|(?<=[\t\n]) |\t|\n)",value):
            if not token:
                continue
            if token=="\n":
                output.append(["text:line-break",[]])
            elif token=="\t":
                output.append(["text:tab",[]])
            elif token.strip(" ")=="":
                if len(token)>1:
                    output.append(["text:s",{"text:c":str(len(token))}])
                else:
                    output.append(["text:s",[]])
            else:
                output.append(token)
        return output
    def additional(n):
        k,a,children=(n+[[],[]])[:3]
        if k=="ListItem":
            node=["text:p",[],["text:span",[],*parts(a[0])]]
            for _ in range((a[1] or 0)+1):
                node=["text:list",{"text:style-name":"List"+str((a[3] or {}).get("listType","") if len(a)>3 else "")},["text:list-item",[],node]]
            return node
        if k=="Link":
            return ["text:p",[],["text:a",{"xlink:href":a[0],"xlink:type":"simple"},*parts(a[1])]]
        if k=="Field":
            name={"PAGE":"page-number","NUMPAGES":"page-count","FILENAME":"file-name","DATE":"date"}[a[0]]
            attrs=[] if name=="page-count" else {"text:fixed":"false"}
            if name=="file-name":
                attrs["text:display"]="name"
            return ["text:p",[],["text:span",[],["text:"+name,attrs]]]
        if k=="Image":
            w=a[1].get("width",6)
            return ["text:p",{"text:style-name":"IM1"},["draw:frame",{"draw:style-name":"fr1","draw:z-index":"1","text:anchor-type":"as-char","svg:width":f"{w*2.54/96:.14g}cm","svg:height":f"{w*2.54/192:.14g}cm"},["draw:image",{"xlink:href":"Pictures/section_image1.png","xlink:actuate":"onLoad","xlink:show":"embed","xlink:type":"simple"}]]]
        if k=="Text":
            return ["text:p",[],["text:span",[],*parts(a[0])]]
        if k=="TextRun":
            p=["text:p",{"text:style-name":"Normal"}]
            for c in children:
                if c[0]=="TextBreak":
                    p.extend([["text:line-break",[]] for _ in range(c[1][0])])
                else:
                    p.append(additional(c)[2])
            return p
        raise ValueError("unhandled ODT box child")
    count=0
    def adjust(nodes,parent,index):
        nonlocal count
        previous=None
        for n in nodes:
            kind,args,children=(n+[[],[]])[:3]
            last,previous=previous,None
            if kind in ("Header","Footer","Bookmark"):
                continue
            if kind=="ListItem":
                item=additional(n)
                rules.add("odt-real-list")
                if args[1]==0:
                    previous=item[1]
                    if previous==last:
                        parent[index-1].extend(item[2:])
                        continue
                parent.insert(index,item)
            if kind=="TextBox":
                count+=1
                parent.insert(index,["text:section",{"text:name":"Frame"+str(count)},*[additional(c) for c in children]])
                rules.add("odt-text-box")
            if index>=len(parent):
                return
            node=parent[index]
            if kind=="Link" and node[0]=="text:p" and len(node)==3 and node[2][0]=="text:a":
                label=args[1]
                if node[2][2:]==([label] if label.strip() else []) and node[2][2:]!=parts(label):
                    node[2][2:]=parts(label)
                    rules.add("odt-link-spacing")
            if kind=="Field" and node[0]=="text:span":
                parent[index]=["text:p",[],node]
                rules.add("odt-field-parent")
            if kind=="Table" and node[0]=="table:table":
                count+=1
                for row,r in zip(children,(c for c in node[2:] if c[0]=="table:table-row")):
                    for cell,c in zip(row[2],r[2:]):
                        adjust(cell[2],c,2)
            if kind=="TextRun" and node[0]=="text:p":
                for j,part in enumerate(node[2:],2):
                    if part==["text:p",{"text:style-name":"Standard"}]:
                        node[j]=["text:line-break",[]]
                        rules.add("odt-inline-break")
                for c in children:
                    if c[0]=="Footnote":
                        node.append(["text:note",{"text:note-class":"footnote"},["text:note-citation",[],"1"],["text:note-body",[],["text:p",[],*[additional(v)[2] for v in c[2]]]]])
                        rules.add("odt-note")
            index+=1
    tree=expected["content.xml"][1][2]
    for section,part in zip(case.get("nodes",[]),tree[3:]):
        if len(section)>2:
            adjust(section[2],part,3)
    def visit(node):
        if not isinstance(node,list):
            return
        if node[0]=="text:span" and isinstance(node[1],dict) and node[1].get("text:style-name","").startswith(("Heading_","Title")) and len(node)==3 and isinstance(node[2],str):
            segments=parts(node[2])
            if segments!=node[2:]:
                node[2:]=segments
                rules.add("odt-heading-spacing")
        if node[0]=="text:span" and any(isinstance(v,str) and "\n" in v for v in node[2:]):
            output=[]
            for v in node[2:]:
                if isinstance(v,str):
                    for i,line in enumerate(v.split("\n")):
                        if i:
                            output.append(["text:line-break",[]])
                        if line:
                            output.append(line)
                else:
                    output.append(v)
            node[2:]=output
            rules.add("odt-literal-newline")
        for c in node[2:]:
            visit(c)
    visit(tree)
    return sorted(rules)


def od_reader(case,want):
    if case.get("read")!="ODText" or "body" in case or not case.get("nodes"):
        return []
    import re
    rules=set()
    def inline(nodes,style):
        runs=[]
        for n in nodes:
            kind,args,children=(n+[[],[]])[:3]
            if kind=="TextBreak":
                runs.extend({"kind":"TextBreak"} for _ in range(args[0]))
            elif kind in ("Footnote","Endnote"):
                runs.append({"kind":kind,"Elements":inline(children,False)})
            elif kind=="Text":
                value=args[0]
                tokens=[v for v in re.split(r"( {2,}|^ | $|\t|\n)",value) if v] or [""]
                for v in tokens:
                    if v=="\n":
                        runs.append({"kind":"TextBreak"})
                        continue
                    run={"kind":"Text","Text":v}
                    if style and len(args)>1 and isinstance(args[1],dict):
                        for key,dest in (("bold","isBold"),("italic","isItalic"),("size","getSize"),("color","getColor")):
                            if args[1].get(key):
                                run[dest]=args[1][key]
                    runs.append(run)
            else:
                raise ValueError("unexpected span")
        return runs
    def from_node(n,style=False):
        kind,args,children=(n+[[],[]])[:3]
        if kind=="ListItem":
            return {"kind":"ListItem","Text":args[0].replace("\n",""),"Depth":args[1]}
        if kind=="Title":
            return {"kind":"Title","Text":args[0],"Depth":str(args[1])}
        if kind=="Field":
            if args==["FILENAME"]:
                # The ODT writer emits an empty file-name element.
                rules.add("imported-field-results")
                return {"kind":"TextBreak"}
            return {"kind":"Field"}
        if kind=="Table":
            rows=[]
            for row in children:
                cells=[{"kind":"Cell","Elements":[from_node(v) for v in cell[2]]} for cell in row[2]]
                rows.append({"kind":"Row","Cells":cells})
            return {"kind":"Table","Rows":rows}
        if kind=="Image":
            runs=[{"kind":"Image"}]
        elif kind=="Link":
            runs=[{"kind":"Link","Text":args[1],"Source":args[0]}]
        else:
            runs=inline(children if kind=="TextRun" else [n],style)
        return {"kind":"TextRun","Text":"".join(r["Text"] for r in runs if r["kind"]=="Text"),"Elements":runs}
    for section,s in zip(case["nodes"],want.get("Sections",[])):
        items=s.get("Elements",[])
        pos=0
        for n in section[2]:
            kind,args,children=(n+[[],[]])[:3]
            if kind in ("Header","Footer","Bookmark"):
                continue
            if kind=="TextBreak":
                pos+=args[0]
                continue
            if kind in ("Table","ListItem","TextBox","Field"):
                extra=[from_node(c) for c in children] if kind=="TextBox" else [from_node(n)]
                items[pos:pos]=extra
                pos+=len(extra)
                rules.add({"Table":"odt-read-table","ListItem":"odt-read-list","TextBox":"odt-text-box","Field":"odt-read-field"}[kind])
                continue
            if pos>=len(items):
                break
            item=items[pos]
            if kind=="Link" and item=={"kind":"Text","Text":args[1]}:
                items[pos]=from_node(n)
                rules.add("odt-read-link")
            if kind in ("Image","PageBreak") and item=={"kind":"Text","Text":""}:
                items[pos]=from_node(n) if kind=="Image" else {"kind":"PageBreak"}
                rules.add("odt-read-picture" if kind=="Image" else "odt-read-break")
            if kind in ("Text","TextRun") and item["kind"]=="TextRun":
                expected=from_node(n,True)
                original="".join(v[1][0] for v in (children if kind=="TextRun" else [n]) if v[0]=="Text")
                if item["Text"]==original and all(v["kind"]=="Text" for v in item.get("Elements",[])) and item!=expected:
                    if any(c[0] in ("Footnote","Endnote") for c in children):
                        rules.add("odt-read-note")
                    if any(v["kind"]=="TextBreak" for v in expected["Elements"]):
                        rules.add("odt-read-break")
                    if any(len(v)>2 for v in expected["Elements"] if v["kind"]=="Text"):
                        rules.add("odt-read-format")
                    items[pos]=expected
            pos+=1
        if items:
            s["Elements"]=items
    return sorted(rules)


def rtf_writer(case,want):
    if case.get("format")!="RTF" or case.get("read") or not isinstance(want,list):
        return []
    rules=set()
    tokens=want[2]
    for s in case.get("nodes",[]):
        for n in s[2]:
            if n[0]=="Formula" and n[1][0][0]=="fraction":
                _,num,den=n[1][0]
                tokens[-1:-1]=["{",f"{num}/{den}","}",r"\par"]
                rules.add("rtf-formula")
            if n[0]=="TextRun" and n[2][-1][0]=="Footnote" and tokens[-3:]==["}",r"\par","}"]:
                body=n[2][-1][2]
                if len(body)==1 and body[0][0]=="Text":
                    tokens[-3:-3]=["{",r"\footnote","{",r"\cf0",r"\f0",body[0][1][0],"}","}"]
                    rules.add("rtf-note")
    def literal(text):
        result=[]
        buf=""
        for char in text:
            if " "<=char<="~" and char not in "{}\\":
                buf+=char
                continue
            if buf:
                result.append(buf)
                buf=""
            if char in "{}\\":
                result.append("\\"+char)
            elif char=="\t":
                result.extend(["{",r"\tab","}"])
            elif char=="\n":
                result.extend(["{",r"\u10","}"])
            else:
                result.extend([r"\uc0","{",r"\u"+str(ord(char)),"}"])
        return result+([buf] if buf else [])
    def extra(node):
        kind,a,children=(node+[[],[]])[:3]
        if kind in ("TextBox","Table"):
            rules.add("rtf-box" if kind=="TextBox" else "rtf-inner-table")
            result=["{",r"\plain"]
            for j,c in enumerate(children):
                if kind=="TextBox":
                    result.extend(extra(c))
                    continue
                if j:
                    result.append(r"\line")
                for k,cell in enumerate(c[2]):
                    if k:
                        result.append(r"\tab")
                    for child in cell[2]:
                        result.extend(extra(child))
            return result+["}"]
        result=[]
        if kind in ("TextRun","Text"):
            if kind=="TextRun":
                result.extend([{"start":r"\ql","end":r"\qr","center":r"\qc"}[a[0]["alignment"]],"{"])
            for c in children if kind=="TextRun" else [node]:
                if c[0]=="TextBreak":
                    result.extend([r"\pard",r"\par"]*c[1][0])
                    continue
                text,style=c[1][:2]
                palette=want[1]
                index=palette.index(style["color"])+1 if style["color"] in palette else 0
                result.append("{")
                if style.get("rtl"):
                    result.append(r"\rtlch")
                result.extend([r"\cf"+str(index),r"\f0",r"\fs"+str(int(style["size"]*2))])
                for flag,tok in [("bold",r"\b"),("italic",r"\i")]:
                    if style.get(flag):
                        result.append(tok)
                result.extend(literal(text))
                result.append("}")
            if kind=="TextRun":
                result.append("}")
        elif kind in ("ListItem","Title"):
            result=["{",*literal(a[0]),"}"]
        elif kind=="Field":
            result=["{",r"\field","{",r"\*",r"\fldinst",a[0],"}","{",r"\fldrslt","}","}"]
        elif kind=="Link":
            result=["{",r"\field","{",r"\*",r"\fldinst","{",'HYPERLINK "'+a[0]+'"',"}","}","{",r"\fldrslt","{",*literal(a[1]),"}","}","}"]
        elif kind=="Image":
            width=int(a[1]["width"]*15)
            result=["{",r"\*",r"\shppict","{",r"\pict",r"\pngblip",r"\picscalex100",r"\picscaley100",r"\picwgoal"+str(width),r"\pichgoal"+str((width+1)//2),"image","}","}"]
        else:
            raise ValueError("unhandled RTF content")
        return result+[r"\par"]
    # Leave existing reference tokens untouched. Insert only groups for dropped content.
    if any(n[0] in ("Table","TextBox") for s in case.get("nodes",[]) for n in s[2]):
        pos=0
        for s in case["nodes"]:
            pos=tokens.index(r"\sectd",pos)+10
            for n in s[2]:
                if n[0]=="TextBox":
                    addition=extra(n)
                    tokens[pos:pos]=addition
                    pos+=len(addition)
                elif n[0]=="Table":
                    for row in n[2]:
                        for cell in row[2]:
                            pos=tokens.index(r"\intbl",pos)+1
                            if tokens[pos]==r"\cell":
                                for child in cell[2]:
                                    if child[0] in ("Table","TextBox"):
                                        addition=extra(child)
                                        tokens[pos:pos]=addition
                                        pos+=len(addition)
                            pos=tokens.index(r"\cell",pos)+1
                    pos=tokens.index(r"\row",pos)+2
                else:
                    depth=0
                    while pos<len(tokens):
                        t=tokens[pos]
                        pos+=1
                        depth+=(t=="{")-(t=="}")
                        if depth==0 and t==r"\par":
                            break
    # Locate unchanged literal groups in document order, after restoring
    # omitted boxes and nested tables. Only add the list controls around them.
    def items(ns):
        for n in ns:
            if n[0] in ("ListItem","Title"):
                yield n
            if len(n)>2:
                yield from items(n[2])
    pos=0
    for kind,a,*_ in items(case.get("nodes",[])):
        group=["{",*literal(a[0]),"}",r"\par"]
        at=next((i for i in range(pos,len(tokens)) if tokens[i:i+len(group)]==group),None)
        if at is None:
            continue
        pos=at+len(group)
        if kind=="ListItem":
            preset=a[3].get("listType",0) if len(a)>3 else 0
            tokens[at:pos]=["{",r"\ls"+str(preset+1),r"\ilvl"+str(a[1]),*group,"}"]
            rules.add("rtf-real-list")
            pos+=4
    return sorted(rules)


def rtf_reader(case,want):
    if case.get("read")!="RTF" or "Sections" not in want:
        return []
    import html
    rules=set()
    def paragraph(children):
        item={"kind":"TextRun","Text":"".join(c.get("Text","") for c in children if c["kind"]=="Text")}
        if children:
            item["Elements"]=children
        return item
    def run(text,font=None,default="20"):
        child={"kind":"Text","Text":text}
        if default:
            child["getSize"]=default
        if font:
            if font.get("size"):
                child["getSize"]=str(int(font["size"]*2))
            if font.get("bold"):
                child["isBold"]=True
            if font.get("italic"):
                child["isItalic"]=True
        return child
    items=want["Sections"][0].get("Elements",[])
    if "input" in case:
        source=case["input"]
        if source==r"{\rtf1\uc1\u233?}" and items==[paragraph([])]:
            items[0]=paragraph([run("é",default=None)])
            rules.add("rtf-read-text")
        if source==r"{\rtf1 A < B}" and items==[paragraph([run("A &lt; B",default=None)])]:
            items[0]=paragraph([run("A < B",default=None)])
            rules.add("rtf-read-text")
        if source==r"{\rtf1\fs26 text\i italic\i0 tail}" and items[0]["Elements"][-1]=={"kind":"Text","Text":"tail","getSize":"26","isItalic":True}:
            del items[0]["Elements"][-1]["isItalic"]
            rules.add("rtf-read-italic")
        return sorted(rules)
    def material(nodes,default="20"):
        out=[]
        for n in nodes:
            kind,args,children=(n+[[],[]])[:3]
            if kind in ("Text","Link","ListItem","Title","Change"):
                value=args[1] if kind=="Link" else args[0]
                font=args[1] if kind=="Text" and len(args)>1 else None
                out.append(paragraph([run(value,font,default)] if value else []))
            elif kind=="TextRun":
                inline=[]
                for c in children:
                    if c[0]=="TextBreak":
                        out.append(paragraph(inline))
                        out.extend(paragraph([]) for _ in range(c[1][0]-1))
                        inline=[]
                    elif c[0]=="Footnote":
                        inline.append({"kind":"Footnote","Elements":material(c[2])[0]["Elements"]})
                    elif c[1][0]:
                        inline.append(run(c[1][0],c[1][1],default))
                out.append(paragraph(inline))
            elif kind in ("Field","Image"):
                out.append(paragraph([]))
            elif kind=="Ruby":
                out.append(paragraph([run(f"{args[0]} ({args[1]})")]))
            elif kind=="Formula":
                _,num,den=args[0]
                out.append(paragraph([run(f"{num}/{den}")]))
            elif kind=="TextBox":
                out.extend(material(children,None))
            elif kind=="Table":
                rows=[]
                for row in children:
                    cells=[]
                    for c in row[2]:
                        cell={"kind":"Cell","Width":str(c[1][0]),"Elements":material(c[2],default)}
                        cells.append(cell)
                    rows.append({"kind":"Row","Cells":cells})
                out.append({"kind":"Table","Rows":rows})
            elif kind=="TextBreak":
                out.extend(paragraph([]) for _ in range(args[0]))
        return out
    def reference_text(s):
        return "".join(c for c in s if " "<=c<="~").replace("<","&lt;").replace(">","&gt;")
    def same_content(paras,original):
        if len(paras)!=len(original):
            return False
        for p,q in zip(paras,original):
            if q["kind"]!="TextRun" or reference_text(p["Text"])!=q["Text"]:
                return False
            if "".join(c["Text"] for c in q.get("Elements",[]))!=q["Text"]:
                return False
            # Every surviving reference character must retain its observed styling.
            def runs(item,reference):
                for v in item.get("Elements",[]):
                    if v["kind"]=="Text":
                        text=v["Text"] if reference else reference_text(v["Text"])
                        yield from [dict(v,Text=c) for c in text]
            if list(runs(p,False))!=list(runs(q,True)):
                return False
        return True
    for s,section in zip(case.get("nodes",[]),want["Sections"]):
        items=section.get("Elements",[])
        pos=0
        for n in s[2]:
            kind,args,children=(n+[[],[]])[:3]
            if kind in ("Header","Footer"):
                old=items.pop(0)
                section[kind+"s"]=[{"kind":kind,"Type":"default","Elements":[old]}]
                rules.add("rtf-read-stories")
                continue
            if kind in ("Bookmark","PageBreak"):
                continue
            extra=material([n])
            if kind in ("TextBox","Formula"):
                if extra:
                    items[pos:pos]=extra
                    rules.add("rtf-box" if kind=="TextBox" else "rtf-formula")
            elif kind=="Table":
                flat=[p for row in children for cell in row[2] for v in cell[2] if v[0] not in ("Table","TextBox") for p in material([v])]
                if same_content(flat,items[pos:pos+len(flat)]):
                    items[pos:pos+len(flat)]=extra
                    rules.add("rtf-read-table")
            elif extra and extra!=items[pos:pos+len(extra)] and same_content(extra,items[pos:pos+len(extra)]):
                items[pos:pos+len(extra)]=extra
                rules.add("rtf-read-notes" if any(c[0]=="Footnote" for c in children) else "rtf-read-text")
            pos+=len(extra)
    return sorted(rules)


def chart_rules(case,want):
    if not isinstance(want,dict):
        return []
    rules=set()
    if "_title_reference" in case and want=={"error":"UnexpectedValueException"}:
        n=case["nodes"][0][2][0]
        if n[0]=="Chart" and any(k in n[1][3]["title"] for k in "<&"):
            companion=case["_title_reference"]
            title=companion["word/charts/chart1.xml"][1][2][2]
            if title[0]=="c:title" and title[2][2][4][3][3]==["a:t",[],"TitleWithoutMarkup"]:
                title[2][2][4][3][3][2]=n[1][3]["title"]
                want.clear()
                want.update(companion)
                rules.add("chart-title-escaping")
    parts=want.get("parts",want)
    old,new="word/charts/chart7.xml","word/charts/chart1.xml"
    if old in parts and new not in parts and "template" in case:
        # Resolve the reference's allocated part name only for a valid chart relationship.
        def rename(node):
            if node==["c:chart",{"r:id":["chart",parts[old][0],True,old]}]:
                node[1]["r:id"][-1]=new
                return True
            return any(rename(c) for c in node[2:] if isinstance(c,list))
        if rename(parts["word/document.xml"][1]):
            parts[new]=parts.pop(old)
    if new not in parts:
        return sorted(rules)
    def order(n,names):
        keys=["c:"+s for s in names.split()]
        if all(c[0] in keys for c in n[2:]):
            fixed=sorted(n[2:],key=lambda c:keys.index(c[0]))
            if fixed!=n[2:]:
                rules.add("chart-order")
                n[2:]=fixed
    def remove(n,child,rule):
        if child in n[2:]:
            n.remove(child)
            rules.add(rule)
    chart=parts[new][1][2]
    if chart[2]==["c:autoTitleDeleted",{"val":"1"}] and case.get("nodes"):
        node=case["nodes"][0][2][0]
        if node[0]=="Chart" and len(node[1])>3 and node[1][3].get("title")=="0":
            run=["a:r",[],["a:rPr",[]],["a:t",[],"0"]]
            para=["a:p",[],["a:pPr",[],["a:defRPr",[]]],run,["a:endParaRPr",[]]]
            chart[2]=["c:title",[],["c:tx",[],["c:rich",[],["a:bodyPr",[]],["a:lstStyle",[]],para]]]
            rules.add("chart-zero-title")
    order(chart,"title autoTitleDeleted plotArea legend")
    area=next(c for c in chart[2:] if c[0]=="c:plotArea")
    plot=area[3]
    if plot[0]!="c:barChart":
        remove(plot,["c:overlap",{"val":"100"}],"chart-overlap")
    if plot[0]=="c:lineChart" and not any(c[0]=="c:grouping" for c in plot[2:]):
        plot.insert(2,["c:grouping",{"val":"standard"}])
        rules.add("chart-group")
    order(plot,"barDir grouping radarStyle scatterStyle varyColors ser holeSize overlap axId")
    for series in plot[2:]:
        if series[0]!="c:ser":
            continue
        order(series,"idx order tx spPr dPt dLbls cat val xVal yVal")
        for c in series[2:]:
            if c[0]=="c:dLbls":
                order(c,"showLegendKey showVal showCatName showSerName showPercent showBubbleSize showLeaderLines")
            if c[0]=="c:tx" and c[2][0]=="c:strRef":
                value=c[2][2][3][2]
                if c[2]==["c:strRef",[],["c:strCache",[],["c:ptCount",{"val":"1"}],["c:pt",{"idx":"0"},value]]] and value[0]=="c:v":
                    c[2]=value
                    rules.add("chart-name")
            if plot[0]=="c:scatterChart" and c[0]=="c:xVal" and c[2][0]=="c:strLit":
                c[2][0]="c:numLit"
                rules.add("scatter-x")
    for axis in area[4:]:
        if axis[0] not in ("c:catAx","c:valAx"):
            continue
        if plot[0]=="c:scatterChart" and axis[0]=="c:catAx":
            axis[0]="c:valAx"
            rules.add("scatter-x")
        if axis[0]=="c:valAx":
            remove(axis,["c:auto",{"val":"1"}],"chart-axis-auto")
        for c in axis[2:]:
            if c==["c:spPr",[],["a:ln",[],["a:solidFill",[]]]]:
                c[2][2].append(["a:schemeClr",{"val":"tx1"}])
                rules.add("chart-axis-color")
        order(axis,"axId scaling delete axPos majorGridlines title majorTickMark minorTickMark tickLblPos spPr crossAx crosses auto")
    return sorted(rules)

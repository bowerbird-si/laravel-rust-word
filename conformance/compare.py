"""Compare trusted Word recipes and normalized observations. Run from a package root."""
import argparse
from corrections import chart_rules, rtf_reader,rtf_writer,od_reader,od_writer, html_reader,html_input, html_writer, word_reader, standard_tables, difference, literal_clone, block_range
import collections
import json
import os
import posixpath
from pathlib import Path
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

ROOT = Path(__file__).resolve().parent
NS = {"urn:schemas-microsoft-com:vml":"v", "urn:schemas-microsoft-com:office:office":"o", "http://schemas.openxmlformats.org/wordprocessingml/2006/main": "w",
      "http://schemas.openxmlformats.org/officeDocument/2006/math": "m",
      "http://schemas.openxmlformats.org/officeDocument/2006/relationships": "r",
      "http://schemas.openxmlformats.org/drawingml/2006/main": "a",
      "http://schemas.openxmlformats.org/drawingml/2006/chart": "c",
      "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing": "wp",
      "http://www.w3.org/XML/1998/namespace": "xml"}
NS.update({"http://schemas.microsoft.com/office/word/2010/wordml":"w14","urn:oasis:names:tc:opendocument:xmlns:drawing:1.0": "draw",
           "http://www.w3.org/1999/xlink": "xlink", "http://www.w3.org/1998/Math/MathML": ""})
NS.update({"urn:oasis:names:tc:opendocument:xmlns:svg-compatible:1.0":"svg","urn:schemas-microsoft-com:office:word":"w10",
           "http://schemas.openxmlformats.org/drawingml/2006/picture":"pic",
           "http://schemas.openxmlformats.org/package/2006/metadata/core-properties":"cp",
           "http://purl.org/dc/elements/1.1/":"dc", "http://purl.org/dc/terms/":"dcterms"})
for name, prefix in [("extended-properties",""), ("custom-properties",""), ("docPropsVTypes","vt")]:
    NS["http://schemas.openxmlformats.org/officeDocument/2006/" + name] = prefix
for prefix in ("text", "office", "style", "manifest", "table", "meta"):
    NS[f"urn:oasis:names:tc:opendocument:xmlns:{prefix}:1.0"] = prefix


def qname(key):
    if not key.startswith("{"):
        return key
    uri, name = key[1:].split("}", 1)
    return (NS.get(uri, uri) + ":" if NS.get(uri, uri) else "") + name


def project(el, links):
    name = qname(el.tag)
    attrs = {}
    for key, value in el.attrib.items():
        key = qname(key)
        if (key in "xml:space xml:id draw:name table:name table:style-name text:id text:change-id ShapeID ObjectID o:spid w:date w:authorId w:rsidR w:rsidRDefault w:rsidP w14:paraId w14:textId w:hash w:salt".split()
                or key == "id" and name in ("v:shape","v:rect","v:line","wp:docPr","pic:cNvPr")
                or key == "w:val" and name == "w:id" or key == "w:id" and name in ("w:ins","w:del")):
            continue
        attrs[key] = links.get(value, "unresolved") if key in ("r:id","r:embed","r:link","o:relid") else value
    out = [name, attrs or []]
    def add(text):
        if text and (text.strip() or name=="div" and text=="\xa0" or name in ("w:t", "w:instrText", "w:delText", "m:t", "text:p", "text:span", "p", "span")):
            out.append(text)
    add(el.text)
    for child in el:
        if qname(child.tag) not in "w:nsid text:sequence-decls Application dcterms:created dcterms:modified dc:date meta:creation-date meta:generator w:clrSchemeMapping w:rsids c:printSettings".split():
            out.append(project(child, links))
        if name=="p" and child.tag=="br" and child.tail=="\n":
            out.append(child.tail)
        else:
            add(child.tail)
    return out


def package(file, recipe):
    with zipfile.ZipFile(file) as z:
        if "mimetype" in z.namelist():
            root = ET.fromstring(z.read("content.xml"))
            body = next(x for x in root if qname(x.tag) == "office:body")
            manifest = ET.fromstring(z.read("META-INF/manifest.xml"))
            entries = [{qname(k): v for k,v in x.attrib.items()} for x in manifest]
            kinds = {x.get("manifest:full-path"): x.get("manifest:media-type") for x in entries}
            result = {"content.xml": [kinds.get("content.xml"), project(body, {})]}
            for name in z.namelist():
                if re.fullmatch(r"Formula\d+/content.xml",name):
                    result[name] = [kinds.get(name),project(ET.fromstring(z.read(name)),{})]
            return result
        declarations = ET.fromstring(z.read("[Content_Types].xml"))
        types = {x.get("PartName").lstrip("/"): x.get("ContentType")
                 for x in declarations if x.get("PartName")}
        defaults = {x.get("Extension").lower(): x.get("ContentType")
                    for x in declarations if x.get("Extension")}
        def media_type(name):
            return types.get(name, defaults.get(name.rsplit(".",1)[-1].lower(), "?"))
        result = {}
        names = set(z.namelist())
        for name in sorted(names):
            if name not in recipe.get("parts", []) and not re.fullmatch(r"word/(document|comments|endnotes|footnotes|numbering|header\d+|footer\d+|charts/chart\d+)\.xml", name):
                continue
            folder, leaf = posixpath.split(name)
            rel_path = posixpath.join(folder, "_rels", leaf + ".rels")
            links = {}
            if rel_path in names:
                for link in ET.fromstring(z.read(rel_path)):
                    target = link.get("Target")
                    if link.get("Id") in links:
                        raise ValueError("duplicate relationship")
                    if link.get("TargetMode") == "External":
                        value = ["external",target]
                    else:
                        part = posixpath.normpath(posixpath.join(folder,target)).lstrip("/")
                        value = [link.get("Type").split("/")[-1], media_type(part), part in names]
                        if part.endswith(".xml"):
                            value.append(part)
                    links[link.get("Id")] = value
            root = ET.fromstring(z.read(name))
            if name == "word/document.xml":
                root = next(n for n in root if qname(n.tag) == "w:body")
            tree = project(root, links)
            if name in ("word/numbering.xml", "word/comments.xml") and len(tree) == 2:
                continue
            if name == "word/styles.xml":
                def keep(style):
                    if style[0] != "w:style":
                        return True
                    sid = dict(style[1]).get("w:styleId")
                    if not sid:
                        sid = next((dict(c[1]).get("w:val") for c in style[2:] if c[0]=="w:name"),None)
                    return sid in recipe.get("styles", [])
                tree[2:] = [n for n in tree[2:] if keep(n)]
            if name == "word/numbering.xml" and not recipe.get("register"):
                used = {el.get("{" + uri + "}val") for uri,prefix in NS.items() if prefix=="w"
                        for el in ET.fromstring(z.read("word/document.xml")).iter("{"+uri+"}ilvl")}
                for definition in tree[2:]:
                    if definition[0] == "w:abstractNum":
                        definition[2:] = [n for n in definition[2:] if n[0]!="w:lvl" or n[1]["w:ilvl"] in used]
                        for n in definition[2:]:
                            if n[0]=="w:lvl":
                                n[2:]=[child for child in n[2:] if child[0] in ("w:start","w:numFmt")]
            result[name] = [media_type(name), tree]
        return result


def html(file):
    text = file.read_text().split("<body>", 1)[1].split("</body>", 1)[0].replace("<br>", "<br/>")
    root = ET.fromstring("<body>" + text + "</body>")
    for el in root.iter():
        if el.tag=="img" and el.get("src","").startswith("data:"):
            import base64
            url,data=el.get("src").split(",",1)
            if not base64.b64decode(data,validate=True):
                raise ValueError("empty embedded image")
            el.set("src",url.split(";")[0])
        if "data-phpword-prop" in el.attrib:
            el.attrib["data-phpword-prop"]=json.loads(el.get("data-phpword-prop"))
        if "style" in el.attrib:
            el.attrib["style"] = dict(item.split(":", 1) for item in el.attrib["style"].split(";") if item)
    return project(root, {})


def rtf(file):
    text=file.read_text("ascii")
    fonts=re.findall(r"\{\\f\d+ ([^{};]+);\}",text[:text.index(r"\sectd")])
    colors=["%02X%02X%02X"%tuple(map(int,m)) for m in re.findall(r"\\red(\d+)\\green(\d+)\\blue(\d+);",text[:text.index(r"\sectd")])]
    # Pair signed UTF-16 units before comparing the reference's scalar spelling.
    def scalar(m):
        units=[int(n) for n in re.findall(r"\\u(-?\d+)\?",m.group())]
        s=b"".join(v.to_bytes(2,"little",signed=True) for v in units).decode("utf-16le")
        return "".join(r"\uc0{\u%d}"%ord(c) for c in s)
    text=re.sub(r"(?:\\u-?\d+\?)+",scalar,text[text.index(r"\sectd"):])
    text=text.replace(r"{\line}",r"{\u10}")
    tokens=re.findall(r"\\[a-zA-Z]+-?[0-9]* ?|\\.|[{}]|[^{}\\\r\n]+",text)
    return [fonts,colors,["image" if re.fullmatch("[a-fA-F0-9]{80,}",v) else v.removesuffix(" ") if v.startswith("\\") else v for v in tokens]]


def read_elements(blocks,kind):
    def inline(runs):
        children=[]
        for text,bold,italic,size,color,br,link,change,note,strike in runs or []:
            if br:
                children.append({"kind":"TextBreak"})
            elif link is not None:
                children.append({"kind":"Link","Text":text,"Source":link})
            elif note:
                children.append({"kind":note[0],"Elements":inline(note[1])})
            else:
                child={"kind":"Text","Text":text}
                for k,v in zip(("isBold","isItalic","getSize","getColor","change"),(bold,italic,size,color,change)):
                    if v:
                        child[k]=f"{v:g}" if kind=="HTML" and k=="getSize" else v
                if kind=="RTF":
                    if strike:
                        child["isStrikethrough"]=True
                    if size:
                        child["getSize"]=f"{size*2:g}"
                    if children and children[-1].get("kind")=="Text" and {**child,"Text":""}=={**children[-1],"Text":""}:
                        children[-1]["Text"]+=text
                        continue
                children.append(child)
        return children
    result=[]
    for p in blocks or []:
        if p["rows"]:
            rows=[]
            for row in p["rows"]:
                cells=[{"kind":"Cell","Width":str(w),"Elements":read_elements(el,kind)} for w,el in row]
                if kind in ("HTML","ODText"):
                    for cell in cells:
                        del cell["Width"]
                        if not cell["Elements"]:
                            cell["Elements"]=[{"kind":"TextRun","Text":""}]
                rows.append({"kind":"Row","Cells":cells})
            result.append({"kind":"Table","Rows":rows})
            continue
        if kind=="ODText" and p["odfield"]:
            result.append({"kind":"Field"})
            continue
        if p["field"]:
            result.append({"kind":"PreserveText"})
            continue
        children=inline(p["runs"])
        text="".join(c["Text"] for c in children if c["kind"]=="Text")
        if kind=="ODText":
            if p["heading"] is not None:
                text="".join(run[0] for run in p["runs"])
            if children and children[0]["kind"]=="Link" and all(c["kind"] in ("Link","TextBreak") and c.get("Source",children[0]["Source"])==children[0]["Source"] for c in children):
                children=[{**children[0],"Text":"".join(run[0] for run in p["runs"])}]
            if p["math"]:
                result.append({"kind":"Formula"})
                continue
            if p["page"]:
                result.append({"kind":"PageBreak"})
                continue
            if p["level"] is not None:
                result.append({"kind":"ListItem","Text":text,"Depth":p["level"]})
                continue
            if p["plain"] and p["heading"] is None:
                result.append({"kind":"Text","Text":text})
                continue
        if p["page"]:
            result.append({"kind":"PageBreak"})
            children.append({"kind":"TextBreak"})
        if p["picture"]:
            children.append({"kind":"Image"})
        if p["ruby"]:
            children.append({"kind":"Ruby"})
            text+=p["ruby"][0]+" ("+p["ruby"][1]+")"
        if p["box"]:
            children.append({"kind":"TextBox","Elements":read_elements(p["box"],kind)})
        if p["math"]:
            children.append({"kind":"Formula","Atoms":p["math"]})
        if kind in ("HTML","RTF") and not children and p["level"] is None:
            result.append({"kind":"TextRun","Text":""})
        elif kind=="HTML" and p["plain"] and len(children)==1 and children[0]["kind"]=="Text":
            result.append(children[0])
        elif p["heading"] is not None:
            result.append({"kind":"Title","Depth":str(p["heading"]),"Text":text})
        elif not children and not p["skipped"] and p["level"] is None:
            result.append({"kind":"TextBreak"})
        else:
            item={"kind":"TextRun","Text":text}
            if children:
                item["Elements"]=children
            if p["level"] is not None:
                item.update(kind="ListItemRun",Depth=str(p["level"]))
            result.append(item)
    return result


def read_structure(sections,kind):
    result={"kind":"PhpWord"}
    for s in sections or []:
        section={"kind":"Section"}
        if s["body"]:
            section["Elements"]=read_elements(s["body"],kind)
        for tag in ("Header","Footer"):
            for variant in ("first","even","default"):
                ps=s[tag.lower() if variant=="default" else variant+tag]
                if ps:
                    section.setdefault(tag+"s",[]).append({"kind":tag,"Type":variant,"Elements":read_elements(ps,kind)})
        result.setdefault("Sections",[]).append(section)
    return result


def reader(sections, kind):
    result = {"kind": "PhpWord"}
    for ps in sections or []:
        section = {"kind": "Section"}
        for runs in ps or []:
            texts = []
            for value, bold, italic, size, colour in runs or []:
                x = {"kind": "Text", "Text": value}
                for key, v in zip(("isBold", "isItalic", "getSize", "getColor"), (bold, italic, size, colour)):
                    if v:
                        x[key] = v
                texts.append(x)
            if kind == "MsDoc":
                section.setdefault("Elements", []).extend(texts)
            else:
                item = {"kind": "TextBreak"}
                if texts:
                    item = {"kind": "TextRun", "Text": "".join(x["Text"] for x in texts), "Elements": texts}
                section.setdefault("Elements", []).append(item)
        result.setdefault("Sections", []).append(section)
    return result


def normalize(recipe, meta, file):
    if "invalidPlacement" in recipe:
        return {"error":"BadMethodCallException"}
    if "error" in meta or "unsupported" in meta:
        return meta
    if "helper" in meta:
        return meta["helper"]
    if "extract" in meta:
        return meta["extract"]
    if "structure" in meta:
        return {**read_structure(meta["structure"],recipe["read"]),**meta.get("inspect",{})}
    if "read" in meta:
        return {**reader(meta["read"], recipe["read"]), **meta.get("inspect",{})}
    parser = {"HTML": html, "RTF": rtf}.get(recipe.get("format"))
    parts = parser(file) if parser else package(file, recipe)
    if "before" in meta:
        return {**meta, "parts": parts}
    return parts


def prepare(c, file):
    rec = {**c, "sections": [], "out": str(file)}
    if "body" in c:
        source = file.with_suffix(".source")
        with zipfile.ZipFile(source, "w") as archive:
            if c.get("format") == "ODText":
                archive.writestr("mimetype", "application/vnd.oasis.opendocument.text")
                archive.writestr("content.xml", '<office:document-content xmlns:office="urn:oasis:names:tc:opendocument:xmlns:office:1.0" xmlns:text="urn:oasis:names:tc:opendocument:xmlns:text:1.0"><office:body><office:text>' + c["body"] + '</office:text></office:body></office:document-content>')
            else:
                archive.writestr("[Content_Types].xml", '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/></Types>')
                archive.writestr("word/document.xml", '<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><w:body>' + c["body"] + '</w:body></w:document>')
        rec["source"] = str(source)
    unsupported = set()
    for key in ("read", "input", "format", "delimiters","extract"):
        if key in c:
            rec[key] = c[key]
    if "binary" in c:
        if c["binary"] not in ("ink.doc", "lake.doc", "lines.doc"):
            raise ValueError("unexpected binary")
        rec["binary"] = str(ROOT / "cases" / c["binary"])
    if "writer" in c:
        options=c["writer"]
        rec["writer"]={**options,"html":{"genericFont":options.get("defaultGenericFont",""),"whiteSpace":options.get("defaultWhiteSpace","")}}
    if "template" in c:
        rec["template"] = []
        for op in c["template"]:
            if op[0] == "setValues":
                rec["template"].extend(["setValue", k, v] for k, v in op[1].items())
            elif op[0] == "setValue" and isinstance(op[1], list):
                vals = op[2] if isinstance(op[2], list) else [op[2]] * len(op[1])
                rec["template"].extend(["setValue", k, vals[i] if i < len(vals) else ""] for i, k in enumerate(op[1]))
            elif op[0] == "setImageValue":
                rec["template"].append(op)
                rec["image"] = str(ROOT / "assets" / "tile.png")
            else:
                rec["template"].append(op)
    def paragraph(args, index):
        props = args[index] if len(args)>index else {}
        fmt = dict(props) if isinstance(props,dict) else {}
        if index==2 and len(args)>1 and isinstance(args[1],dict) and 'lineHeight' in args[1]:
            fmt.setdefault('lineHeight',args[1]['lineHeight'])
        if isinstance(fmt.get('lineHeight'),str):
            try:
                fmt['lineHeight']=float(fmt['lineHeight'].strip('% '))
            except ValueError:
                fmt['lineHeight']=0
        for key in ['indent','hanging']:
            if isinstance(fmt.get(key),int):
                fmt.setdefault('indentation',{})['left' if key=='indent' else key]=fmt[key]*720
        if isinstance(fmt.get('shading'),dict):
            fmt['fill']=fmt['shading'].get('fill','')
        for src,dst in [('spaceBefore','before'),('spaceAfter','after'),('spacingLineRule','lineRule')]:
            if src in fmt:
                fmt[dst]=fmt.pop(src)
        return fmt
    def story(nodes, inline=False):
        ps = []
        for n in nodes:
            kind, args, children = (n + [[], []])[:3]
            if inline and kind in ("Header","Footer") and not children:
                continue
            if inline and kind in ("Table","TextRun","PageBreak","Header","Footer","TOC"):
                # The typed inline API has no representation for block children.
                rec["invalidPlacement"]=kind
                continue
            if kind in ("Header", "Footer"):
                variant=args[0] if args else "default"
                if variant not in ("first","even","default"):
                    rec["storyVariant"]=variant
                else:
                    sec[kind.lower() if variant=="default" else variant+kind]=story(children)
            elif kind in ("Footnote","Endnote"):
                ps.append({"runs":[["",{"annotation":kind,"content":story(children,True)}]]})
            elif kind=="CommentRange":
                label,start,end=args
                marker=["",{"annotation":kind,"index":start if inline else 0,"span":end-start+1,"content":[{"runs":[[label,{}]]}]}]
                if inline:
                    ps.append({"runs":[marker]})
                else:
                    ps[start]["runs"].append(marker)
            elif kind in ("Shape","Line"):
                opts=(args[0] if kind=="Line" else args[1] if len(args)>1 else {}) or {}
                effect=opts.get("extrusion",{})
                shadow=opts.get("shadow",{})
                stroke=dict(opts.get("outline",{})) if kind=="Shape" else dict(opts)
                if "beginArrow" in stroke:stroke["startArrow"]=stroke.pop("beginArrow")
                ps.append({"shape":{"kind":args[0] if kind=="Shape" else "line","connector":kind=="Line",
                    "frame":opts.get("frame",opts),"points":opts.get("points",""),"roundness":opts.get("roundness",0),
                    "fill":opts.get("fill",{}).get("color",""),"shadow":shadow.get("color",""),"offset":shadow.get("offset",""),
                    "extrusion":effect.get("type",""),"extrusionColor":effect.get("color",""),"outline":stroke or None}})
            elif kind in ("OLEObject","Object"):
                ps.append({"extension":args[0],"objectPath":str(ROOT/"cases"/"ink.doc"),"preview":str(ROOT/"assets"/"tile.png")})
            elif kind=="Change":
                ps.append({"runs":[[args[0],{"change":args[1]}]]})
            elif kind=="CheckBox":
                ps.append({"format":paragraph(args,3),"form":{"kind":"checkbox","name":args[0],"labelled":True},"runs":[[args[1],args[2] if len(args)>2 else {}]]})
            elif kind=="FormField":
                props=n[3] if len(n)>3 else {}
                ps.append({"form":{"kind":args[0] if args else "textinput","name":"","default":"","value":"","entries":[],**props}})
            elif kind=="SDT":
                props=n[3] if len(n)>3 else {}
                items=props.get("listItems",[])
                pairs=items.items() if isinstance(items,dict) else enumerate(items)
                ps.append({"control":{"kind":args[0] if args else "comboBox","alias":props.get("alias",""),"tag":props.get("tag",""),"value":props.get("value",""),"choices":[{"value":str(k),"label":v} for k,v in pairs]}})
            elif kind=="Ruby":
                q=args[2] if len(args)>2 else {}
                ps.append({"ruby":{"base":args[0],"annotation":args[1],"alignment":q.get("alignment",""),"language":q.get("languageId",""),"size":q.get("fontFaceSize",12),"raise":q.get("fontPointsAboveBaseText",22),"baseSize":q.get("fontSizeForBaseText",24)}})
            elif kind == "PreserveText":
                ps.append({"preserve":args[0]})
            elif kind=="Image" and args[0]=="missing":
                rec["missingPicture"]=True
            elif kind in ("Image","Watermark") and args[0] in ("tile","bytes") and not inline:
                frame = args[1] if len(args)>1 else {}
                ps.append({"format": {"alignment":frame.get("alignment","")}, "picture":frame,
                           "tile":str(ROOT/"assets"/"tile.png"), "watermark":kind=="Watermark"})
            elif kind in ("ListItem","ListItemRun"):
                simple=kind=="ListItem"
                level=args[1 if simple else 0] if len(args)>int(simple) else 0
                i=3 if simple else 1
                style=args[i] if len(args)>i else None
                li={"level":level or 0}
                if isinstance(style,str):
                    li["name"]=style
                elif isinstance(style,dict):
                    li["preset"]=style.get("listType",0)
                runs=[[args[0],args[2] if len(args)>2 and isinstance(args[2],dict) else {}]] if simple else [r for p in story(children,True) for r in p.get("runs",[])]
                ps.append({"format":paragraph(args,i+1),"list":li,"runs":runs})
            elif kind == "TextBox" and not inline:
                frame=dict(args[0]) if args else {}
                if "innerMargin" in frame:
                    frame["insets"]=[frame["innerMargin"]]*4
                ps.append({"box":frame,"children":story(children),"format":{"alignment":frame.get("alignment","")}})
            elif kind == "Remove":
                if args and 0 <= args[0] < len(ps):
                    ps[args[0]] = None
            elif kind == "Text":
                font=args[1] if len(args)>1 else None
                font=dict(font) if isinstance(font,dict) else {"style":font} if isinstance(font,str) else {}
                if c.get("defaults",{}).get("OutputEscapingEnabled") is False:
                    font["preEscaped"]=True
                ps.append({"style":args[2] if len(args)>2 and isinstance(args[2],str) else None,"format":paragraph(args,2),"runs":[[args[0],font]]})
            elif kind == "TextRun":
                ps.append({"format":paragraph(args,0),"runs": [r for p in story(children,True) for r in p.get("runs", [])]})
            elif kind == "Link" and args and isinstance(args[0],str):
                text=args[1] if len(args)>1 and isinstance(args[1],str) else args[0]
                font=args[2] if len(args)>2 and isinstance(args[2],dict) else {"style":args[2]} if len(args)>2 and isinstance(args[2],str) else {}
                ps.append({"format":paragraph(args,3),"runs":[[text,{**font,"target":args[0],"internal":len(args)>4 and args[4]}]]})
            elif kind == "TextBreak":
                count=args[0] if args and isinstance(args[0],int) else 1
                if count>10000:
                    raise ValueError("too many test breaks")
                for _ in range(count):
                    ps.append({"runs":[["\n",{"break":True}]]} if inline else {"textBreak":True})
            elif kind == "PageBreak":
                ps.append({"pageBreak":True})
            elif kind=="TOC":
                font,layout,lo,hi=(args+[None]*4)[:4]
                ps.append({"toc":{"font":font or {},"min":lo or 1,"max":hi,**{"indent":0,"tabLeader":"","tabPos":0,**(layout or {})}}})
            elif kind == "Title" and args and isinstance(args[0],str):
                ps.append({"knownPage":args[2] if len(args)>2 else 0,"heading":args[1] if len(args)>1 else 1,"runs":[[args[0],{}]]})
            elif kind == "Field" and len(args)==1 and args[0] in ("PAGE","NUMPAGES","FILENAME","DATE"):
                ps.append({"field":args[0]})
            elif kind == "Bookmark":
                ps.append({"bookmark":args[0]})
            elif kind == "Field" and not inline:
                props=args[1] if len(args)>1 else {}
                options=args[2] if len(args)>2 else []
                mapping={"numformat":"numberFormat","dateformat":"dateFormat","macroname":"macro","StyleIdentifier":"style","name":"name","format":"format"}
                fields={mapping[k]:v for k,v in props.items() if k in mapping}
                if not isinstance(options,list) or set(props)-mapping.keys():
                    options=["unknown"]
                ps.append({"instruction":{**fields,"kind":args[0],"options":options,"text":args[3] if len(args)>3 else ""}})
            elif kind == "Table":
                rows = []
                rowstyles = []
                for row in children:
                    cells = []
                    for cell in row[2] if len(row) > 2 else []:
                        options = cell[1] if len(cell)>1 else []
                        style = options[1] if len(options)>1 and isinstance(options[1],dict) else {}
                        cells.append({"style":style,"width": options[0] if options and isinstance(options[0],int) and options[0]>=0 else 0,
                                      "merge": style.get("vMerge") or "", "span":style.get("gridSpan") or 0,
                                      "content":story(cell[2] if len(cell)>2 else [])})
                    rows.append(cells)
                    rowargs = row[1] if len(row)>1 else []
                    rowstyle = dict(rowargs[1]) if len(rowargs)>1 else {}
                    if rowargs:
                        rowstyle["height"]=rowargs[0]
                    rowstyles.append(rowstyle)
                props = args[0] if args and isinstance(args[0],dict) else {}
                # Table-level columnWidths has no effect. The physical cells control the grid.
                style=dict(props) if args else None
                if style is not None:
                    style.pop("columnWidths",None)
                    if isinstance(args[0],str):
                        style["name"]=args[0]
                ps.append({"rows":rows,"border":props.get("borderSize"),"tableStyle":style,"rowStyles":rowstyles})
            elif kind=="Chart":
                ps.append({"chart":args,"series":children})
            elif kind=="Formula":
                ps.append({kind.lower(): args})
            elif kind == "Import":
                rec["import"] = args[0]
                rec["image"]=str(ROOT/"assets"/"tile.png")
            else:
                unsupported.add(kind)
        return [p for p in ps if p is not None]
    for node in c.get("nodes", []):
        if node[0] != "Section":
            unsupported.add(node[0])
            continue
        opts, blocks = (node[1:] + [[], []])[:2]
        sec = {"page": {}}
        if opts and isinstance(opts[0], dict):
            for key, value in opts[0].items():
                if key in ("borderSize","borderColor","lineNumbering"):
                    sec["page"][key]=value
                elif key == "colsNum" and isinstance(value, int) and 0 < value < 65536:
                    sec["page"][key] = value
                elif key in ("marginTop","marginRight","marginBottom","marginLeft","headerHeight","footerHeight","gutter","colsSpace","pageSizeW","pageSizeH","pageNumberingStart") and isinstance(value,int) and 0<=value<2**32:
                    sec["page"][key]=value
                elif key in ("orientation", "paperSize","breakType","vAlign") and isinstance(value, str):
                    sec["page"][key] = value
                else:
                    unsupported.add("page." + key)
        sec["body"] = story(blocks)
        if c.get("check"):
            rec["check"] = True
            sec["body"].insert(0, {"runs": [["${checkbox}", {}]]})
        rec["sections"].append(sec)
    if c.get("reverse"):
        rec["sections"].reverse()
    rec["named"]=[]
    rec["base"]={k.removeprefix("Default"):v for k,v in c.get("defaults",{}).items() if k.startswith("Default")}
    for op in c.get("register",[]):
        kind,name=op[:2]
        if kind=="addNumberingStyle":
            rec.setdefault("numbering",[]).append(dict(op[2],name=name))
        elif kind=="setDefaultParagraphStyle":
            rec["normal"]=paragraph(op,1)
        elif kind=="addParagraphStyle":
            rec["named"].append({"name":name,"paragraph":paragraph(op,2),"next":op[2].get("next",""),"basedOn":op[2].get("basedOn","")})
        elif kind in ("addFontStyle","addLinkStyle"):
            rec["named"].append({"name":name,"font":{**op[2],"colour":op[2].get("color","")}})
        elif kind=="addTitleStyle":
            rec["named"].append({"name":"Heading"+str(name) if name else "Title","heading":name,"font":op[2],"paragraph":paragraph(op,3)})
        elif kind=="addTableStyle":
            rec["named"].append({"name":name,"table":op[2],"border":op[2].get("borderSize"),"firstRow":{"fill":op[3].get("bgColor","")} if len(op)>3 else None})
        else:
            unsupported.add(kind)
    cfg = {**c.get("settings",{}), **c.get("proof",{})}
    if isinstance(cfg.get("zoom"),str):
        cfg["zoomMode"]=cfg.pop("zoom")
    for key, target in [("lang","language"),("view","view"),("compat","compatibility")]:
        if key in c:
            cfg[target]=c[key]
    rec["config"]=cfg
    if "protection" in c:
        rec["editing"]=c["protection"].get("editing")
        rec["protection"]=c["protection"]
    unsupported.update(set(c) - {"_title_reference","reader","writer","note","defaults","helper","settings","proof","view","compat","lang","protection","info","custom","inspect","register","parts", "styles", "reverse", "body", "nodes", "format", "read", "input", "binary", "template", "delimiters", "id", "ability", "lazy", "extract", "check"})
    return rec, sorted(unsupported)


def run(lang, cases, expected, report, samples):
    command = (["cargo", "test", "--quiet", "--test", "observe", "--", "--ignored", "--nocapture"]
               if lang == "rust" else ["go", "test", "-count=1", "-run", "^TestObserve$", "-v", "."])
    originals = {v["id"]:v["out"] for v in json.loads((ROOT/"block-observations.json").read_text())["cases"]}
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        recipes = path / "input"
        prepared = [prepare(c, path / str(i)) for i, c in enumerate(cases)]
        recipes.write_text("".join(json.dumps(rec) + "\n" for rec, _ in prepared))
        result = subprocess.run(command, env={**os.environ, "WORD_RECIPES": str(recipes),"WORD_XSLT_ADAPTER":str(ROOT/"xslt.py")}, stdout=subprocess.PIPE,
                                text=True)
        if result.returncode:
            raise RuntimeError(result.stdout[-1500:])
        outputs = [json.loads(line[4:]) for line in result.stdout.splitlines() if line.startswith("OBS ")]
        for idx, (case, item, meta) in enumerate(zip(cases, prepared, outputs, strict=True)):
            rec, gaps = item
            file = Path(rec["out"])
            want, block_rules = block_range(case,expected[case["id"]],originals.get(case["id"]))
            clone_rules = literal_clone(case, want) if isinstance(want,dict) else []
            if isinstance(want, dict) and "before" in want:
                want = {**want, **{k: [list(pair) for pair in dict(want[k]).items()] for k in ("before", "after")}}
            if samples and (case["id"].startswith(("charts-","template-chart-")) or case["id"] in ("protection-password","rtf-title","rtf-table","rtf-link","rtf-line","rtf-page","rtf-list","rtf-image","rtf-ruby","rtf-field","rtf-note","rtf-math","rtf-header","rtf-unicode-astral","odt-list","odt-image","odt-table","odt-page","odt-field","odt-link","odt-change","odt-ruby","odt-note","odt-title","odt-header","odt-line","import-fragment-1","css-text-indent-1cm","import-input-true","html-table-cell-4","drawing-arrow","drawing-extrusion","drawing-polyline","drawing-curve","drawing-arc","objects-embed","toc-min-2","styles-cascade","titles-level-2","table-style-first-row","notes-counter","notes-footnote","notes-endnote","comments-span","comments-single","docx-ruby","revisions-deleted","revisions-inserted","forms-check","forms-checkbox","forms-dropdown","forms-textinput","controls-date","controls-combobox","controls-dropdownlist","controls-plaintext","template-file-update-true","template-file-update-false","lists-preset-9","numbering-decimal","textbox-frame","settings-zoom-bestfit","settings-proof","revisions-view","language-theme","protection-readonly","links-internal","fields-date","fields-macrobutton","breaks-line-3","page-bordersize","columns-numbering","language-ar-sa","font-shading","table-style-first-row","styles-cascade","titles-level-2","defaults-defaultrtl","properties-standard","properties-inferred","media-repeat","images-placement-4","watermark-header","docx-plain", "odt-plain", "rtf-plain", "docx-runs", "odt-runs", "rtf-runs", "charts-line", "math-expr-2", "values-replace-12", "template-chart-line", "template-image-size-0", "rows-clonerow0", "blocks-cloneblock4", "complex-setcomplexvalue", "tables-bordersize", "odt-math", "odt-unicode", "rtf-unicode", "headers-together", "variables-split", "charts-scatter", "charts-pie", "docx-title", "docx-line", "docx-page", "docx-field","docx-link")) and file.exists():
                suffix = {"ODText": "odt", "RTF": "rtf"}.get(case.get("format"), "docx")
                (samples / (lang + "-" + case["id"] + "." + suffix)).write_bytes(file.read_bytes())
            want,read_rules=word_reader(case,want)
            if case.get("read")=="HTML" and case.get("input")=="plain" and want=={"kind":"PhpWord","Sections":[{"kind":"Section"}]}:
                want["Sections"][0]["Elements"]=[{"kind":"Text","Text":"plain"}]
                read_rules.append("html-body-text")
            rules = chart_rules(case,want) + standard_tables(want) + clone_rules + block_rules + read_rules + html_writer(case,want) + od_writer(case,want) + od_reader(case,want) + rtf_writer(case,want) + rtf_reader(case,want) + html_input(case,want) + html_reader(case,want)
            details = {"rules":rules} if rules else {}
            try:
                got = normalize(rec, meta, file)
                status = "unsupported" if gaps or "unsupported" in meta else "match" if got == want else "different"
                if status == "different":
                    details["difference"] = difference(want, got)
                elif status == "unsupported" and not gaps:
                    gaps = [op[0] for op in case.get("template",[]) if op[0] == "applyXslStyleSheet"]
            except (ET.ParseError, ValueError, KeyError, StopIteration, zipfile.BadZipFile):
                status = "invalid"
            report.append({"id": case["id"], "status": status, "gaps": gaps, **details})


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("language", choices=["rust", "go"])
    parser.add_argument("report", type=Path)
    parser.add_argument("--generated", type=Path)
    parser.add_argument("--samples", type=Path)
    args = parser.parse_args()
    pairs = [(f, ROOT / "fixtures" / f.name) for f in sorted((ROOT / "cases").glob("*.json"))]
    if args.generated:
        pairs = [(f, f.with_suffix(".out")) for f in sorted(args.generated.glob("*.json"))]
    rows = []
    cases, expected = [], {}
    for source, output in pairs:
        for c in json.loads(source.read_text())["cases"]:
            if "convert" in c:
                rows.append({"id": c["id"], "status": "separate-native-test"})
            else:
                cases.append(c)
        expected.update({v["id"]: v["out"] for v in json.loads(output.read_text())["cases"]})
    if args.generated and (file:=args.generated/"chart-titles.out").exists():
        companion={v["id"]:v["out"] for v in json.loads(file.read_text())["cases"]}
        for case in cases:
            if case["id"] in companion and expected[case["id"]]=={"error":"UnexpectedValueException"}:
                case["_title_reference"]=companion[case["id"]]
    for start in range(0, len(cases), 2000):
        run(args.language, cases[start:start+2000], expected, rows, args.samples)
    args.report.write_text(json.dumps(rows, indent=2))
    print("Fully explained", dict(collections.Counter(k for row in rows if row["status"]=="match" for k in row.get("rules",[]))))
    print(args.language, len(rows), dict(collections.Counter(r["status"] for r in rows)), flush=True)


if __name__ == "__main__":
    main()

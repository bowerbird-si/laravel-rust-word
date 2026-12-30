"""Compare trusted Word recipes and normalized observations. Run from a package root."""
import argparse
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
for prefix in ("text", "office", "style", "manifest"):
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
        if key in ("xml:space", "xml:id") or (key == "id" and name == "wp:docPr"):
            continue
        attrs[key] = links.get(value, "unresolved") if key in ("r:id","r:embed","r:link","o:relid") else value
    out = [name, attrs or []]
    def add(text):
        if text and (text.strip() or name in ("w:t", "m:t", "text:p", "text:span", "p", "span")):
            out.append(text)
    add(el.text)
    for child in el:
        out.append(project(child, links))
        add(child.tail)
    return out


def package(file):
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
            if not re.fullmatch(r"word/(document|header\d+|footer\d+|charts/chart\d+)\.xml", name):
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
            result[name] = [media_type(name), project(root, links)]
        return result


def html(file):
    text = file.read_text().split("<body>", 1)[1].split("</body>", 1)[0].replace("<br>", "<br/>")
    root = ET.fromstring("<body>" + text + "</body>")
    for el in root.iter():
        if "style" in el.attrib:
            el.attrib["style"] = dict(item.split(":", 1) for item in el.attrib["style"].split(";") if item)
    return project(root, {})


def rtf(file):
    text = file.read_text()
    tokens = re.findall(r"\\[a-zA-Z]+-?[0-9]* ?|\\.|[{}]|[^{}\\\r\n]+", text[text.index(r"\sectd"):])
    return [["Arial"], [], [v.removesuffix(" ") if v.startswith("\\") else v for v in tokens]]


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
    if "error" in meta or "unsupported" in meta:
        return meta
    if "extract" in meta:
        return meta["extract"]
    if "read" in meta:
        return reader(meta["read"], recipe["read"])
    parts = {"HTML": html, "RTF": rtf}.get(recipe.get("format"), package)(file)
    if "before" in meta:
        return {**meta, "parts": parts}
    return parts


def prepare(c, file):
    rec = {"sections": [], "out": str(file)}
    unsupported = set()
    for key in ("read", "input", "format", "delimiters","extract"):
        if key in c:
            rec[key] = c[key]
    if "binary" in c:
        if c["binary"] not in ("ink.doc", "lake.doc", "lines.doc"):
            raise ValueError("unexpected binary")
        rec["binary"] = str(ROOT / "cases" / c["binary"])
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
            if kind in ("Header", "Footer"):
                sec[kind.lower()] = story(children)
            elif kind == "Text":
                ps.append({"format":paragraph(args,2),"runs": [[args[0], (args[1] if len(args) > 1 and isinstance(args[1], dict) else {})]]})
            elif kind == "TextRun":
                ps.append({"format":paragraph(args,0),"runs": [r for p in story(children,True) for r in p.get("runs", [])]})
            elif kind == "Link" and args and isinstance(args[0],str):
                text=args[1] if len(args)>1 and isinstance(args[1],str) else args[0]
                ps.append({"runs":[[text,{"target":args[0],"internal":len(args)>4 and args[4]}]]})
            elif kind == "TextBreak":
                count=args[0] if args and isinstance(args[0],int) else 1
                if count>10000:
                    raise ValueError("too many test breaks")
                for _ in range(count):
                    ps.append({"runs":[["\n",{"break":True}]]} if inline else {"textBreak":True})
            elif kind == "PageBreak":
                ps.append({"pageBreak":True})
            elif kind == "Title" and args and isinstance(args[0],str):
                ps.append({"heading":args[1] if len(args)>1 else 1,"runs":[[args[0],{}]]})
            elif kind == "Field" and len(args)==1 and args[0] in ("PAGE","NUMPAGES","FILENAME","DATE"):
                ps.append({"field":args[0]})
            elif kind == "Table":
                rows = []
                for row in children:
                    cells = []
                    for cell in row[2] if len(row) > 2 else []:
                        options = cell[1] if len(cell)>1 else []
                        style = options[1] if len(options)>1 and isinstance(options[1],dict) else {}
                        cells.append({"width": options[0] if options and isinstance(options[0],int) and options[0]>=0 else 0,
                                      "merge": style.get("vMerge") or "", "span":style.get("gridSpan") or 0,
                                      "content":story(cell[2] if len(cell)>2 else [])})
                    rows.append(cells)
                props = args[0] if args and isinstance(args[0],dict) else {}
                ps.append({"rows":rows,"border":props.get("borderSize")})
            elif kind in ("Chart", "Formula"):
                ps.append({kind.lower(): args})
            elif kind == "Import":
                rec["import"] = args[0]
            else:
                unsupported.add(kind)
        return ps
    for node in c.get("nodes", []):
        if node[0] != "Section":
            unsupported.add(node[0])
            continue
        opts, blocks = (node[1:] + [[], []])[:2]
        sec = {"page": {}}
        if opts and isinstance(opts[0], dict):
            for key, value in opts[0].items():
                if key == "colsNum" and isinstance(value, int) and 0 < value < 65536:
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
    unsupported.update(set(c) - {"nodes", "format", "read", "input", "binary", "template", "delimiters", "id", "ability", "lazy", "extract", "check"})
    return rec, sorted(unsupported)


def run(lang, cases, expected, report, samples):
    command = (["cargo", "test", "--quiet", "--test", "observe", "--", "--ignored", "--nocapture"]
               if lang == "rust" else ["go", "test", "-count=1", "-run", "^TestObserve$", "-v", "."])
    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp)
        recipes = path / "input"
        prepared = [prepare(c, path / str(i)) for i, c in enumerate(cases)]
        recipes.write_text("".join(json.dumps(rec) + "\n" for rec, _ in prepared))
        result = subprocess.run(command, env={**os.environ, "WORD_RECIPES": str(recipes)}, stdout=subprocess.PIPE,
                                text=True)
        if result.returncode:
            raise RuntimeError(result.stdout[-1500:])
        outputs = [json.loads(line[4:]) for line in result.stdout.splitlines() if line.startswith("OBS ")]
        for idx, (case, item, meta) in enumerate(zip(cases, prepared, outputs, strict=True)):
            rec, gaps = item
            file = Path(rec["out"])
            want = expected[case["id"]]
            if isinstance(want, dict) and "before" in want:
                want = {**want, **{k: [list(pair) for pair in dict(want[k]).items()] for k in ("before", "after")}}
            if samples and case["id"] in ("docx-plain", "odt-plain", "rtf-plain", "docx-runs", "odt-runs", "rtf-runs", "charts-line", "math-expr-2", "values-replace-12", "template-chart-line", "template-image-size-0", "rows-clonerow0", "blocks-cloneblock4", "complex-setcomplexvalue", "tables-bordersize", "odt-math", "odt-unicode", "rtf-unicode", "headers-together", "variables-split", "charts-scatter", "charts-pie", "docx-title", "docx-line", "docx-page", "docx-field","docx-link") and file.exists():
                suffix = {"ODText": "odt", "RTF": "rtf"}.get(case.get("format"), "docx")
                (samples / (lang + "-" + case["id"] + "." + suffix)).write_bytes(file.read_bytes())
            try:
                got = normalize(rec, meta, file)
                status = "unsupported" if gaps or "unsupported" in meta else "match" if got == want else "different"
            except (ET.ParseError, ValueError, KeyError, StopIteration, zipfile.BadZipFile):
                status = "invalid"
            report.append({"id": case["id"], "status": status, "gaps": gaps})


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
    for start in range(0, len(cases), 2000):
        run(args.language, cases[start:start+2000], expected, rows, args.samples)
    args.report.write_text(json.dumps(rows, indent=2))
    print(args.language, len(rows), dict(collections.Counter(r["status"] for r in rows)), flush=True)


if __name__ == "__main__":
    main()

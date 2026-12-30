"""Generate companion observations for titles the reference cannot serialize."""
import json,sys
from pathlib import Path
src,dest=map(Path,sys.argv[1:])
cases=[]
for f in sorted(src.glob("*.json")):
    observations={v["id"]:v["out"] for v in json.loads(f.with_suffix(".out").read_text())["cases"]}
    for c in json.loads(f.read_text())["cases"]:
        if observations[c["id"]]!={"error":"UnexpectedValueException"}:
            continue
        if not c.get("nodes") or c["nodes"][0][2][0][0]!="Chart":
            continue
        style=c["nodes"][0][2][0][1][3]
        if "<" in style["title"] or "&" in style["title"]:
            style["title"]="TitleWithoutMarkup"
            cases.append(c)
dest.write_text(json.dumps({"cases":cases}))

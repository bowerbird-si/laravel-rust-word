"""Check locally generated samples only. Never pass uploaded files to an office suite."""
import argparse
from pathlib import Path
import subprocess
import tempfile
import zipfile


def validate(samples, schema, xmllint, office):
    files = sorted(f for f in samples.iterdir() if f.suffix in {".docx", ".odt", ".rtf"})
    if not files or len({f.stem for f in files}) != len(files):
        raise ValueError("use a nonempty directory with distinct sample names")
    if any(f.is_symlink() or not f.is_file() for f in files):
        raise ValueError("expected local regular files")
    count = 0
    for f in files:
        if f.suffix != ".docx":
            continue
        with zipfile.ZipFile(f) as archive:
            for name in archive.namelist():
                if not name.startswith("word/") or not name.endswith(".xml"):
                    continue
                xsd = "dml-chart.xsd" if name.startswith("word/charts/") else "wml.xsd"
                check = subprocess.run(
                    [xmllint, "--nonet", "--noout", "--schema", schema / xsd, "-"],
                    input=archive.read(name), stderr=subprocess.PIPE, timeout=30)
                if check.returncode:
                    raise ValueError(f"{f.name} {name}: {check.stderr.decode(errors='replace')}")
                count += 1
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp)
        profile = (out / "profile").as_uri()
        run = subprocess.run(
            [office, "-env:UserInstallation=" + profile, "--headless", "--convert-to", "pdf",
             "--outdir", out, *files], capture_output=True, timeout=300, text=True)
        if run.returncode or "repair" in (run.stderr + run.stdout).lower():
            raise ValueError("office conversion failed or reported a repair")
        for f in files:
            pdf = out / (f.stem + ".pdf")
            with pdf.open("rb") as stream:
                if stream.read(5) != b"%PDF-":
                    raise ValueError(f"no PDF for {f.name}")
    print(f"Validated {count} Word XML parts and converted {len(files)} samples")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("samples", type=Path)
    parser.add_argument("schema", type=Path, help="ECMA-376 Part 4 transitional schemas with local xml.xsd imports")
    parser.add_argument("--xmllint", default="xmllint")
    parser.add_argument("--office", default="soffice")
    args = parser.parse_args()
    validate(args.samples.resolve(), args.schema.resolve(), args.xmllint, args.office)

"""A data folder for the Made library screenshots, from real made things: the decks and
documents earlier live and desktop runs made (.oscar/made-*), copied into one fresh data
folder in the old layout (slug files, Creations/<title>/ with "(2)" copies, no names), so
OSCAR's own migration files them. The sources are only read.
Usage: python tests/made-library-data.py <new data folder>"""
import json, os, shutil, sqlite3, sys

ROOT = os.path.join(os.path.dirname(__file__), "..", ".oscar")
SOURCES = [  # oldest first, as they were made
    "made-live-1796162973410",
    "made-1796165970579",
    "made-live-1796165008639",
    "made-live-1796166750335",
    "made-live-1796167008972",
]
out = os.path.abspath(sys.argv[1])
first = os.path.join(ROOT, SOURCES[0])
os.makedirs(out)
src = sqlite3.connect(f"file:{os.path.join(first, 'oscar.sqlite')}?mode=ro", uri=True)
db = sqlite3.connect(os.path.join(out, "oscar.sqlite"))
src.backup(db)
src.close()
db.execute("DELETE FROM artifact_versions")
db.execute("DELETE FROM artifacts")
creations = os.path.join(out, "OSCAR folder", "Creations")
os.makedirs(creations)
cols = [r[1] for r in db.execute("PRAGMA table_info(artifact_versions)")]
for name in SOURCES:
    s = sqlite3.connect(f"file:{os.path.join(ROOT, name, 'oscar.sqlite')}?mode=ro", uri=True)
    for (aid, kind, title, created) in s.execute("SELECT id,kind,title,created FROM artifacts ORDER BY id"):
        new = db.execute("INSERT INTO artifacts(kind,title,turn,created) VALUES (?,?,NULL,?)", (kind, title, created)).lastrowid
        vcols = [r[1] for r in s.execute("PRAGMA table_info(artifact_versions)")]
        for row in s.execute(f"SELECT {','.join(vcols)} FROM artifact_versions WHERE artifact=? ORDER BY n", (aid,)):
            v = dict(zip(vcols, row))
            kept = os.path.join(out, "artifacts", str(new), f"v{v['n']}")
            shutil.copytree(v["folder"], kept)
            v["artifact"], v["folder"] = new, kept
            keep = [c for c in cols if c in v and c != "id"]
            db.execute(f"INSERT INTO artifact_versions({','.join(keep)}) VALUES ({','.join('?' * len(keep))})", [v[c] for c in keep])
    # Its copies in the old Creations/<title>/, beside any thing of the same title.
    old = os.path.join(ROOT, name, "OSCAR folder", "Creations")
    for d in os.listdir(old) if os.path.isdir(old) else []:
        to = os.path.join(creations, d)
        os.makedirs(to, exist_ok=True)
        for f in os.listdir(os.path.join(old, d)):
            p = os.path.join(old, d, f)
            stem, ext = os.path.splitext(f)
            t, k = os.path.join(to, f), 2
            while os.path.exists(t):
                t, k = os.path.join(to, f"{stem} ({k}){ext}"), k + 1
            if os.path.isfile(p) and not any(open(p, "rb").read() == open(os.path.join(to, x), "rb").read() for x in os.listdir(to)):
                shutil.copy2(p, t)
    s.close()
db.commit()
print(json.dumps([r for r in db.execute("SELECT id,kind,title FROM artifacts")]))

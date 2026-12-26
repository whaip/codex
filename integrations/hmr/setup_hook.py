"""Install a user-owned Codex hook without touching the Codex distribution."""
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
from uuid import uuid4

sys.path.insert(0, str(Path(__file__).resolve().parent))
import recall


def write(path, data):
    if path.exists():
        if path.read_bytes() == data:
            return
        shutil.copy2(path, path.with_name(path.name + ".bak-" + uuid4().hex))
    with tempfile.NamedTemporaryFile(dir=path.parent, delete=False) as temp:
        temp.write(data)
    os.replace(temp.name, path)


def install(home, python, remove=False):
    import tomlkit
    home = home.resolve()
    folder = home / "hmr-recall"
    target = folder / "recall.py"
    hooks = home / "hooks.json"
    cfg = home / "config.toml"
    doc = json.loads(hooks.read_bytes()) if hooks.exists() else {}
    entries = doc.setdefault("hooks", {}).setdefault(recall.EVENT, [])
    if not isinstance(entries, list):
        raise ValueError("Unexpected hooks.json")
    command = f'{python} -I "{target}"'
    if not re.fullmatch(r"[A-Za-z0-9_.:/\\-]+", str(python)) or re.search(r'[%!$&^|\x60"]', str(target)):
        raise ValueError("Use a private Python path without spaces or shell syntax")
    entry = {"hooks": [{"type": "command", "command": command, "timeout": 4,
                        "statusMessage": "HMR recall"}]}
    if remove:
        if entry in entries:
            entries.remove(entry)
            write(hooks, json.dumps(doc, ensure_ascii=False, indent=2).encode())
        return
    conf = tomlkit.parse(cfg.read_text(encoding="utf-8-sig"))
    if "features" not in conf:
        conf["features"] = tomlkit.table()
    features = conf["features"]
    if features.get("hooks") is False:
        raise ValueError("Hooks explicitly disabled in config.toml")
    if entry not in entries:
        if str(target) in json.dumps(doc).replace("\\\\", "\\") or str(target) in cfg.read_text(encoding="utf-8-sig"):
            raise ValueError("Review existing custom HMR hook before installing")
        entries.append(entry)
    folder.mkdir(exist_ok=True)
    settings = folder / "settings.json"
    if not settings.exists():
        write(settings, json.dumps(recall.DEFAULTS, indent=2).encode())
    write(target, Path(recall.__file__).read_bytes())
    if "hooks" not in features:
        features["hooks"] = True
        write(cfg, tomlkit.dumps(conf).encode())
    write(hooks, json.dumps(doc, ensure_ascii=False, indent=2).encode())


if __name__ == "__main__":
    home = Path(sys.argv[1])
    install(home, Path(sys._base_executable), "--remove" in sys.argv)
    print("Done. Restart Codex and review HMR recall in /hooks.")

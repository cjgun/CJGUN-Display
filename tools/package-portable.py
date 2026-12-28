"""Assemble the unsigned portable RC1 test using the verified RC1 data files."""
from hashlib import sha256
from pathlib import Path
import shutil
import subprocess
import sys
import zipfile


def digest(path):
    return sha256(path.read_bytes()).hexdigest()


def assemble():
    archive = Path("rc1.zip")
    if digest(archive) != "dac92c8156c81fc09688c6e815a91b5b43bc6320d27a838ac205ab1aefad2e65":
        raise ValueError("Unexpected RC1 SHA-256")
    folder = Path("portable/CJGUN-Display")
    folder.mkdir(parents=True)
    with zipfile.ZipFile(archive) as source:
        for item in source.namelist():
            name = item.removeprefix("CJGUN-Display/")
            if name == "WebView2Loader.dll" or (name.startswith("themes/") and name.endswith(".cjtheme")):
                target = folder / name
                target.parent.mkdir(exist_ok=True)
                target.write_bytes(source.read(item))
    if digest(folder / "WebView2Loader.dll") != "465a7ddfb3a0da4c3965daf2ad6ac7548513f42329b58aebc337311c10ea0a6f":
        raise ValueError("Unexpected WebView2 loader")
    themes = sorted((folder / "themes").glob("*.cjtheme"))
    if len(themes) != 23:
        raise ValueError("Expected 23 themes")
    for theme in themes:
        with zipfile.ZipFile(theme) as package:
            if package.testzip() is not None:
                raise ValueError(theme.name)
    for name in ("CJGUN-Display.exe", "CJGUN-Video.exe"):
        shutil.copyfile(Path("unsigned") / name, folder / name)
    for name in ("README.md", "CREDITS.md", "THEME.md", "CHECKS.md"):
        shutil.copyfile(name, folder / name)
    shutil.copytree("notices", folder / "notices")
    shutil.copyfile("ui/OFL-RussoOne.txt", folder / "notices/OFL-RussoOne.txt")
    editor = folder / "constructor"
    editor.mkdir()
    shutil.copyfile("constructor/README.md", editor / "README.md")
    subprocess.run([sys.executable, "tools/constructor.py", str(editor / "index.html")], check=True)
    files = sorted(path for path in folder.rglob("*") if path.is_file())
    manifest = "".join(f"{digest(path)}  {path.relative_to(folder).as_posix()}\n" for path in files)
    (folder / "SHA256SUMS.txt").write_bytes(manifest.encode("utf-8"))
    print(f"Verified {len(themes)} themes, packaged {len(files)} files plus SHA256SUMS.txt")


if __name__ == "__main__":
    assemble()

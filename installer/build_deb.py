"""Pure-Python Ubuntu/Debian .deb packager for TexForge (zero external tools required)."""
import io
import os
import sys
import tarfile
import time


def add_bytes(tf: tarfile.TarFile, arcname: str, data: bytes, mode: int = 0o644):
    ti = tarfile.TarInfo(name=arcname)
    ti.size = len(data)
    ti.mode = mode
    ti.mtime = int(time.time())
    ti.uid = 0
    ti.gid = 0
    ti.uname = "root"
    ti.gname = "root"
    tf.addfile(ti, io.BytesIO(data))


def add_dir(tf: tarfile.TarFile, arcname: str, mode: int = 0o755):
    ti = tarfile.TarInfo(name=arcname)
    ti.type = tarfile.DIRTYPE
    ti.mode = mode
    ti.mtime = int(time.time())
    ti.uid = 0
    ti.gid = 0
    ti.uname = "root"
    ti.gname = "root"
    tf.addfile(ti)


def ar_entry(name: str, data: bytes) -> bytes:
    header = (
        f"{name:<16}"
        f"{int(time.time()):<12}"
        f"{0:<6}"
        f"{0:<6}"
        f"{'100644':<8}"
        f"{len(data):<10}"
        f"`\n"
    ).encode("ascii")
    assert len(header) == 60
    pad = b"\n" if len(data) % 2 == 1 else b""
    return header + data + pad


def build_deb(binary_path: str, icon_path: str, out_deb: str, version: str = "0.1.0"):
    bin_bytes = open(binary_path, "rb").read()
    icon_bytes = open(icon_path, "rb").read()
    installed_kb = max(1, (len(bin_bytes) + len(icon_bytes) + 1023) // 1024)

    control_txt = (
        f"Package: texforge\n"
        f"Version: {version}\n"
        f"Section: editors\n"
        f"Priority: optional\n"
        f"Architecture: amd64\n"
        f"Installed-Size: {installed_kb}\n"
        f"Depends: libc6 (>= 2.31), libgl1 | libegl1, libx11-6 | libwayland-client0\n"
        f"Recommends: zenity | kdialog, xdg-utils\n"
        f"Maintainer: TexForge <texforge@localhost>\n"
        f"Description: Modern native Rust LaTeX Studio\n"
        f" Fast Rust LaTeX IDE featuring a bundled pdfLaTeX compiler,\n"
        f" non-destructive PDF highlights and pop-up comment notes,\n"
        f" and bidirectional Live Preview editing with change tracking.\n"
    ).encode("utf-8")

    desktop_txt = (
        "[Desktop Entry]\n"
        "Version=1.0\n"
        "Type=Application\n"
        "Name=TexForge\n"
        "GenericName=LaTeX Studio\n"
        "Comment=Modern native Rust LaTeX IDE with built-in pdfLaTeX compiler\n"
        "Exec=/usr/bin/texforge %F\n"
        "Icon=texforge\n"
        "Terminal=false\n"
        "Categories=Office;Publishing;TextEditor;Science;\n"
        "MimeType=text/x-tex;\n"
    ).encode("utf-8")

    # control.tar.gz
    ctrl_buf = io.BytesIO()
    with tarfile.open(fileobj=ctrl_buf, mode="w:gz", format=tarfile.GNU_FORMAT) as tf:
        add_bytes(tf, "./control", control_txt, 0o644)
    control_tar = ctrl_buf.getvalue()

    # data.tar.gz
    data_buf = io.BytesIO()
    with tarfile.open(fileobj=data_buf, mode="w:gz", format=tarfile.GNU_FORMAT) as tf:
        for d in [
            "./usr",
            "./usr/bin",
            "./usr/share",
            "./usr/share/applications",
            "./usr/share/icons",
            "./usr/share/icons/hicolor",
            "./usr/share/icons/hicolor/256x256",
            "./usr/share/icons/hicolor/256x256/apps",
        ]:
            add_dir(tf, d)
        add_bytes(tf, "./usr/bin/texforge", bin_bytes, 0o755)
        add_bytes(tf, "./usr/share/applications/texforge.desktop", desktop_txt, 0o644)
        add_bytes(tf, "./usr/share/icons/hicolor/256x256/apps/texforge.png", icon_bytes, 0o644)
    data_tar = data_buf.getvalue()

    os.makedirs(os.path.dirname(out_deb), exist_ok=True)
    with open(out_deb, "wb") as f:
        f.write(b"!<arch>\n")
        f.write(ar_entry("debian-binary", b"2.0\n"))
        f.write(ar_entry("control.tar.gz", control_tar))
        f.write(ar_entry("data.tar.gz", data_tar))

    print(f"Built {out_deb} ({os.path.getsize(out_deb)} bytes)")


if __name__ == "__main__":
    build_deb(sys.argv[1], sys.argv[2], sys.argv[3])

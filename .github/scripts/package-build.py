"""Check the release version and archive only the selected executable."""

import hashlib
import os
from pathlib import Path
import subprocess
import sys
import tarfile
import tomllib
import zipfile


def main():
    version = os.environ["ITUNESHA_VERSION"]
    with Path("Cargo.toml").open("rb") as manifest:
        if tomllib.load(manifest)["package"]["version"] != version:
            raise SystemExit(f"Cargo.toml must declare iTunesHA {version} for this workflow.")

    if sys.argv[1] == "check-version":
        return
    if sys.argv[1] != "package":
        raise SystemExit("Use check-version or package.")

    triple = os.environ["TARGET"]
    target = os.environ["DISTRIBUTION"]
    windows = triple.endswith("-windows-msvc")
    executable = Path("target") / triple / "release" / ("itunesha.exe" if windows else "itunesha")
    if triple != "armv7-unknown-linux-gnueabihf":
        version_output = subprocess.check_output([str(executable), "--version"], text=True).strip()
        if version_output != f"itunesha {version}":
            raise SystemExit("The executable reports a different version from the workflow.")

    dist = Path("dist")
    dist.mkdir(exist_ok=True)
    suffix = ".zip" if windows else ".tar.gz"
    archive = dist / f"itunesha-v{version}-{target}{suffix}"
    if windows:
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED) as output:
            output.write(executable, executable.name)
    else:
        with tarfile.open(archive, "w:gz") as output:
            output.add(executable, arcname=executable.name, recursive=False)

    with archive.open("rb") as stream:
        checksum = hashlib.file_digest(stream, "sha256").hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(
        f"{checksum}  {archive.name}\n", encoding="ascii", newline="\n"
    )


if __name__ == "__main__":
    main()

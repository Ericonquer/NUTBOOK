#!/usr/bin/env python3
import argparse
import base64
import hashlib
import os
from pathlib import Path
import plistlib
import re
import struct
import subprocess
import tarfile
from tempfile import TemporaryDirectory


def verify_checksum(directory, name):
    checksum = (directory / f"{name}.sha256").read_text().strip()
    digest = hashlib.sha256()
    with (directory / name).open("rb") as installer:
        for chunk in iter(lambda: installer.read(1024 * 1024), b""):
            digest.update(chunk)
    if not re.fullmatch(r"[0-9a-f]{64}", checksum) or checksum != digest.hexdigest():
        raise ValueError(f"checksum mismatch for {name}")


def verify_macos_archive(archive, public_key, version, arch):
    with TemporaryDirectory(prefix="nutbook-release-signature-") as temp:
        key_file = Path(temp) / "public.key"
        key_file.write_bytes(public_key)
        sig_file = Path(temp) / "archive.minisig"
        sig_file.write_bytes(base64.b64decode(Path(f"{archive}.sig").read_bytes().strip(), validate=True))
        subprocess.run(["minisign", "-Vm", archive, "-p", key_file, "-x", sig_file, "-q"], check=True)

    with tarfile.open(archive, "r:gz") as bundle:
        with bundle.extractfile("NUTBOOK.app/Contents/Info.plist") as source:
            info = plistlib.load(source)
        with bundle.extractfile("NUTBOOK.app/Contents/MacOS/NUTBOOK") as executable:
            magic, cpu = struct.unpack("<II", executable.read(8))
    cpu_by_arch = {"x64": 0x01000007, "aarch64": 0x0100000C}
    if (info.get("CFBundleShortVersionString"), info.get("CFBundleIdentifier"), info.get("CFBundleExecutable")) != (
        version, "com.hayley.nutbook", "NUTBOOK"
    ):
        raise ValueError(f"unexpected application identity or version in {archive.name}")
    if magic != 0xFEEDFACF or cpu != cpu_by_arch[arch]:
        raise ValueError(f"unexpected architecture in {archive.name}")


def verify(directory, tag):
    if not re.fullmatch(r"v[0-9]+\.[0-9]+\.[0-9]+([-.][0-9A-Za-z.-]+)?", tag):
        raise ValueError("invalid release tag")
    version = tag[1:]
    installers = [f"NUTBOOK_{version}_{suffix}" for suffix in ("x64.dmg", "aarch64.dmg", "x64-setup.exe")]
    archives = {arch: f"NUTBOOK_{version}_{arch}.app.tar.gz" for arch in ("x64", "aarch64")}
    expected = {name for installer in installers for name in (installer, f"{installer}.sha256")}
    expected.update(name for archive in archives.values() for name in (archive, f"{archive}.sig"))
    actual = {path.name for path in directory.iterdir() if path.is_file() and path.stat().st_size > 0}
    if actual != expected or len(list(directory.iterdir())) != len(expected):
        raise ValueError(f"unexpected release inventory: missing {sorted(expected - actual)}, extra {sorted(actual - expected)}")
    for installer in installers:
        verify_checksum(directory, installer)
    public_key = base64.b64decode(os.environ["NUTBOOK_UPDATE_PUBLIC_KEY"].strip(), validate=True)
    for arch, archive in archives.items():
        verify_macos_archive(directory / archive, public_key, version, arch)
    print(f"Verified {len(expected)} release assets for {tag}, including both macOS update signatures.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("tag")
    parser.add_argument("directory", type=Path)
    args = parser.parse_args()
    verify(args.directory, args.tag)

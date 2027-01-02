#!/usr/bin/env python3
"""Upload the prepared EestiWord site to Bunny storage.

Uses BUNNY_KEY as the storage AccessKey. Uploads every file in the publish folder to
https://storage.bunnycdn.com/eestiword. Never reads, writes or deletes anything under
the vabamorf/ prefix.
"""

from __future__ import annotations

import json
import os
import sys
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
PUBLISH = ROOT / "dist" / "eestiword-publish"
ZONE = "https://storage.bunnycdn.com/eestiword"
PROTECTED = "vabamorf"


def access_key() -> str:
    key = os.environ.get("BUNNY_KEY", "").strip()
    if not key:
        raise SystemExit("BUNNY_KEY is not set")
    return key


def request(method: str, url: str, key: str, data: bytes | None = None, content_type: str | None = None) -> bytes:
    headers = {"AccessKey": key}
    if content_type:
        headers["Content-Type"] = content_type
    req = urllib.request.Request(url, data=data, headers=headers, method=method)
    try:
        with urllib.request.urlopen(req) as response:
            return response.read()
    except urllib.error.HTTPError as error:
        body = error.read().decode("utf-8", "replace")
        raise SystemExit(f"{method} {url} failed: {error.code} {body}") from error


def list_dir(key: str, prefix: str = "") -> list[dict]:
    url = f"{ZONE}/{prefix}" if prefix else f"{ZONE}/"
    raw = request("GET", url, key)
    if not raw:
        return []
    payload = json.loads(raw.decode("utf-8"))
    if not isinstance(payload, list):
        raise SystemExit(f"unexpected listing for {url}")
    return payload


def upload_file(key: str, local: Path, remote: str) -> None:
    if remote == PROTECTED or remote.startswith(f"{PROTECTED}/"):
        raise SystemExit(f"refusing to write protected path {remote}")
    url = f"{ZONE}/{remote}"
    request("PUT", url, key, local.read_bytes(), "application/octet-stream")
    print(f"uploaded {remote}")


def delete_file(key: str, remote: str) -> None:
    if remote == PROTECTED or remote.startswith(f"{PROTECTED}/"):
        raise SystemExit(f"refusing to delete protected path {remote}")
    request("DELETE", f"{ZONE}/{remote}", key)
    print(f"deleted {remote}")


def stale_app_file(name: str, keep: set[str]) -> bool:
    if name in keep or name == PROTECTED:
        return False
    return (
        name.startswith("wordcraft-web-")
        or name.startswith("wordcraft-")
        and name.endswith(".ico")
        or name.startswith("eestiword-")
        and (name.endswith(".js") or name.endswith(".wasm") or name.endswith(".ico"))
    )


def main() -> None:
    if not PUBLISH.is_dir():
        raise SystemExit(f"missing {PUBLISH}; run eestiword/prepare-web.py --assemble first")
    key = access_key()
    keep: set[str] = set()
    for path in sorted(PUBLISH.rglob("*")):
        if not path.is_file():
            continue
        remote = path.relative_to(PUBLISH).as_posix()
        upload_file(key, path, remote)
        keep.add(remote)
        keep.add(remote.split("/", 1)[0])
    for entry in list_dir(key):
        name = str(entry.get("ObjectName") or "")
        if not name or entry.get("IsDirectory"):
            continue
        if stale_app_file(name, keep):
            delete_file(key, name)
    print("published https://app.eestiword.ee/ and https://www.eestiword.ee/")


if __name__ == "__main__":
    main()

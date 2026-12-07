#!/usr/bin/env python3
"""Download and vendor official Google libphonenumber XML metadata.

Usage:
    python scripts/sync_metadata.py [--tag v9.0.45]
"""

from __future__ import annotations

import argparse
import hashlib
import re
import urllib.request
import xml.etree.ElementTree as ET
from pathlib import Path

DEFAULT_TAG = "v9.0.45"
REPO_ROOT = Path(__file__).resolve().parent.parent
DATA_DIR = REPO_ROOT / "crates" / "phoneoxide-core" / "data"
RAW_BASE = "https://raw.githubusercontent.com/google/libphonenumber/{tag}/resources/{filename}"
TAG_URL = "https://github.com/google/libphonenumber/releases/tag/{tag}"

FILES = (
    "PhoneNumberMetadata.xml",
    "PhoneNumberAlternateFormats.xml",
)


def fetch_bytes(url: str) -> bytes:
    req = urllib.request.Request(url, headers={"User-Agent": "phoneoxide-sync-metadata/0.1"})
    with urllib.request.urlopen(req, timeout=30) as resp:
        return resp.read()


def sha256_hex(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def strip_ws(pattern: str) -> str:
    return re.sub(r"\s+", "", pattern)


def analyze_metadata(primary_xml: bytes, alt_xml: bytes) -> dict[str, int]:
    primary_root = ET.fromstring(primary_xml)
    territories = primary_root.findall(".//territory")
    non_geo = sum(1 for t in territories if t.attrib.get("id") == "001")
    geo = len(territories) - non_geo
    calling_codes = len({t.attrib["countryCode"] for t in territories})
    primary_formats = len(primary_root.findall(".//numberFormat"))

    patterns: list[str] = []
    for t in territories:
        for attr in ("internationalPrefix", "nationalPrefixForParsing", "leadingDigits"):
            if attr in t.attrib:
                val = strip_ws(t.attrib[attr])
                if val:
                    patterns.append(val)
        for nf in t.findall(".//numberFormat"):
            if "pattern" in nf.attrib:
                val = strip_ws(nf.attrib["pattern"])
                if val:
                    patterns.append(val)
            for ld in nf.findall("leadingDigits"):
                if ld.text:
                    val = strip_ws(ld.text)
                    if val:
                        patterns.append(val)
        for nnp in t.findall(".//nationalNumberPattern"):
            if nnp.text:
                val = strip_ws(nnp.text)
                if val:
                    patterns.append(val)

    alt_root = ET.fromstring(alt_xml)
    alt_territories = alt_root.findall(".//territory")
    alt_formats = alt_root.findall(".//numberFormat")
    alt_patterns: list[str] = []
    for nf in alt_formats:
        if "pattern" in nf.attrib:
            val = strip_ws(nf.attrib["pattern"])
            if val:
                alt_patterns.append(val)
        for ld in nf.findall("leadingDigits"):
            if ld.text:
                val = strip_ws(ld.text)
                if val:
                    alt_patterns.append(val)

    all_patterns = patterns + alt_patterns
    return {
        "territories_total": len(territories),
        "territories_geo": geo,
        "territories_non_geo": non_geo,
        "calling_codes": calling_codes,
        "primary_number_formats": primary_formats,
        "primary_patterns_total": len(patterns),
        "alt_calling_codes": len(alt_territories),
        "alt_number_formats": len(alt_formats),
        "alt_patterns_total": len(alt_patterns),
        "patterns_total": len(all_patterns),
        "patterns_unique": len(set(all_patterns)),
    }


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--tag", default=DEFAULT_TAG, help=f"Upstream git tag (default: {DEFAULT_TAG})")
    args = parser.parse_args()
    tag: str = args.tag
    version = tag.lstrip("v")

    DATA_DIR.mkdir(parents=True, exist_ok=True)
    downloaded: dict[str, bytes] = {}
    for filename in FILES:
        url = RAW_BASE.format(tag=tag, filename=filename)
        print(f"Fetching {url} ...")
        data = fetch_bytes(url)
        (DATA_DIR / filename).write_bytes(data)
        downloaded[filename] = data
        print(f"  wrote {len(data):,} bytes (sha256={sha256_hex(data)[:16]}...)")

    stats = analyze_metadata(
        downloaded["PhoneNumberMetadata.xml"],
        downloaded["PhoneNumberAlternateFormats.xml"],
    )

    lines = [
        f"version={version}",
        f"tag={tag}",
        f"tag_url={TAG_URL.format(tag=tag)}",
        "license=Apache-2.0",
        f"primary_xml_bytes={len(downloaded['PhoneNumberMetadata.xml'])}",
        f"primary_xml_sha256={sha256_hex(downloaded['PhoneNumberMetadata.xml'])}",
        f"alt_xml_bytes={len(downloaded['PhoneNumberAlternateFormats.xml'])}",
        f"alt_xml_sha256={sha256_hex(downloaded['PhoneNumberAlternateFormats.xml'])}",
    ]
    for key, val in stats.items():
        lines.append(f"{key}={val}")

    meta_file = DATA_DIR / "METADATA_VERSION"
    meta_file.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"Wrote {meta_file}:")
    for line in lines:
        print(f"  {line}")


if __name__ == "__main__":
    main()

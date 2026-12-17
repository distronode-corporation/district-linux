#!/usr/bin/env python3

# SPDX-FileCopyrightText: Distronode Corporation
#
# SPDX-License-Identifier: Apache-2.0

"""Assert that the version is written down consistently, and optionally that it
matches a release tag.

    python3 scripts/check-version.py            # the workspace, CHANGELOG.md and
                                                # the AppStream metadata agree
    python3 scripts/check-version.py v0.1.0     # ...and with this tag
    python3 scripts/check-version.py 0.1.0      # a bare version works too
    python3 scripts/check-version.py --self-test  # test release mentions without reading the tree
    python3 scripts/check-version.py --help     # show usage without checking the tree

Where the version lives:

    Cargo.toml           [workspace.package] version   the one literal
    crates/*/Cargo.toml  version.workspace = true      inherit it, never restate it
    CHANGELOG.md         the newest `## [x.y.z] - date` once a release exists
    the metainfo         the newest <release>          always (see below)
                         each screenshot's link        at the tag vx.y.z
    README.md and        the current release, its      the newest release in
    SECURITY.md          package names and series      CHANGELOG.md

A member crate that writes its own version literal is an error even when the
number agrees today, because nothing would keep it agreeing after the next bump.

The changelog check starts to bite at the first release. Until then
`## [Unreleased]` is the only heading and there is nothing to compare.

The AppStream metadata (crates/district-app/data/com.distronode.DistrictAI.
metainfo.xml) is what a software centre shows, and the packages install it, so
its newest <release> is always the version in Cargo.toml. While CHANGELOG.md
has no section for that version the release is `type="development"`; once it
has one, the release is stable (no `type`, or `type="stable"`) and carries the
section's date.

The metainfo's screenshots are linked at the release's tag,
https://raw.githubusercontent.com/distronode-corporation/district-linux/vx.y.z/...,
so the metadata a tag holds names the pictures that tag holds. Every link must
name the tag of the version in Cargo.toml; scripts/check-screenshots.py holds
the rest of each link to a committed picture.

README.md and SECURITY.md tell people which release to install and which is
supported: the release they call current, the package file names in the install
commands, and the supported `x.y.x` series. Every such mention must name the
newest release in CHANGELOG.md, so the pull request that makes a release changes
them with it. Each file must still hold at least one mention, so that rewording
it cannot quietly retire the check.

With a tag, the version must equal the tag and CHANGELOG.md must have a section
for it, because that section is what the release notes are made from; the
metainfo must then call it a stable release of that date.

Run by the `repo` job in .github/workflows/ci.yml on every push and pull request,
with no argument, and by the `guard` job in release.yml with the tag.
"""

from __future__ import annotations

import argparse
import re
import sys
import tomllib
import xml.etree.ElementTree as ElementTree
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
METAINFO = ROOT / "crates/district-app/data/com.distronode.DistrictAI.metainfo.xml"
# Where the metainfo's screenshots are fetched from, before the ref.
RAW = "https://raw.githubusercontent.com/distronode-corporation/district-linux/"

# `## [1.2.3] - 2026-01-31`, the Keep a Changelog release heading. The first
# capture is whatever sits between the brackets (`Unreleased` is filtered out
# afterwards), the second the date after it, when there is one.
HEADING = re.compile(r"^## \[([^\]]+)\](?: - (\S+))?", re.MULTILINE)
DATE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
SEMVER = re.compile(r"^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$")

# Where README.md and SECURITY.md name the current release. Each pattern's one
# group is a version, except SERIES, whose group is the `x.y` of `x.y.x`.
RELEASE_MENTIONS = (
    re.compile(r"\b(\d+\.\d+\.\d+\S*?) is the current release"),
    re.compile(r"\[(\d[^\]]*)\]\(https://github\.com/distronode-corporation/district-linux/releases/latest\)"),
    re.compile(r"\bdistrict-ai_(\d[^_\s`]*?)-1_amd64\.deb"),
    re.compile(r"\bdistrict-ai_(\d[^_\s`]*?)_x86_64\.flatpak"),
)
SERIES = re.compile(r"\b(\d+\.\d+)\.x \(the current release")
RELEASE_DOCS = ("README.md", "SECURITY.md")


def load_toml(path: Path) -> dict:
    with path.open("rb") as fh:
        return tomllib.load(fh)


def workspace() -> tuple[str, list[str]]:
    manifest = load_toml(ROOT / "Cargo.toml")["workspace"]
    return manifest["package"]["version"], manifest["members"]


def members_restating_a_version(members: list[str]) -> list[str]:
    """Members whose `version` is anything other than `{ workspace = true }`."""
    bad = []
    for member in members:
        package = load_toml(ROOT / member / "Cargo.toml")["package"]
        if package.get("version") != {"workspace": True}:
            bad.append(f"{member}/Cargo.toml: version = {package.get('version')!r}")
    return bad


def changelog_releases() -> list[tuple[str, str]]:
    """(version, date) of each release in CHANGELOG.md, newest first (the file's
    own order). The date is empty when the heading has none."""
    text = (ROOT / "CHANGELOG.md").read_text(encoding="utf-8")
    return [(v, d) for v, d in HEADING.findall(text) if v.lower() != "unreleased"]


def metainfo_releases() -> list[tuple[str, str, str]]:
    """(version, date, type) of each <release> in the AppStream metadata, newest
    first (the file's own order). A missing attribute is empty, except `type`,
    which AppStream reads as `stable` when it is absent."""
    releases = ElementTree.parse(METAINFO).getroot().find("releases")
    if releases is None:
        return []
    return [
        (r.get("version", ""), r.get("date", ""), r.get("type", "stable"))
        for r in releases.findall("release")
    ]


def metainfo_errors(version: str, dated: dict[str, str]) -> list[str]:
    """What is wrong with the metainfo's newest release, given the workspace's
    version and the dates of CHANGELOG.md's released versions."""
    name = "the metainfo"
    releases = metainfo_releases()
    if not releases:
        return [f"{name} has no <release> (it needs one for {version})"]
    newest, date, kind = releases[0]
    errors = []
    if newest != version:
        errors.append(f"{name}'s newest <release> is {newest!r} but Cargo.toml says {version}")
    elif version in dated:
        if kind != "stable":
            errors.append(
                f"{name} calls {version} type={kind!r}, but CHANGELOG.md has released it;"
                " a released version is stable (drop the type)"
            )
        if date != dated[version]:
            errors.append(
                f"{name} dates {version} {date or '(no date)'!s} but CHANGELOG.md says"
                f" {dated[version] or '(no date)'}"
            )
    elif kind != "development":
        errors.append(
            f"{name} calls {version} type={kind!r}, but CHANGELOG.md has no section for it"
            " yet; until it does, the release is type=\"development\""
        )
    if not DATE.match(date):
        errors.append(f"{name}'s <release version={newest!r}> needs a date=\"YYYY-MM-DD\"")
    return errors


def screenshot_errors(version: str) -> list[str]:
    """Each screenshot link in the metainfo that is not at the tag v`version`."""
    prefix = f"{RAW}v{version}/"
    screenshots = ElementTree.parse(METAINFO).getroot().find("screenshots")
    links = [] if screenshots is None else screenshots.findall("screenshot/image")
    return [
        f"the metainfo's screenshot {link!r} is not at the tag v{version} ({prefix}...)"
        for link in ((image.text or "").strip() for image in links)
        if not link.startswith(prefix)
    ]


def release_mention_errors(released: str, name: str, text: str) -> list[str]:
    """Each mention of the current release in `text` (the file `name`) that is
    not `released`, or one error if the file mentions no release at all."""
    errors = []
    found = 0
    for number, line in enumerate(text.splitlines(), start=1):
        for pattern in RELEASE_MENTIONS:
            for match in pattern.finditer(line):
                found += 1
                if match.group(1) != released:
                    errors.append(
                        f"{name}:{number} names {match.group(1)} as the current release,"
                        f" but CHANGELOG.md's newest release is {released}"
                    )
        for match in SERIES.finditer(line):
            found += 1
            series = released.rsplit(".", 1)[0]
            if match.group(1) != series:
                errors.append(
                    f"{name}:{number} supports {match.group(1)}.x as the current series,"
                    f" but CHANGELOG.md's newest release is {released}"
                )
    if not found:
        errors.append(
            f"{name} no longer names the current release anywhere this script looks"
            " (RELEASE_MENTIONS); change the patterns with the wording"
        )
    return errors


def self_test() -> int:
    """Check each release pattern against a snippet, without reading the tree."""
    latest = "https://github.com/distronode-corporation/district-linux/releases/latest"
    stale = "README.md:2 names 1.2.2 as the current release"
    cases = [
        # Each stale form stands alone so another match cannot hide a broken pattern.
        ("current release", "1.2.3 is the current release", None),
        ("old release", "# Install\n1.2.2 is the current release", stale),
        ("old link", f"# Install\n[1.2.2]({latest})", stale),
        ("old deb", "# Install\ndistrict-ai_1.2.2-1_amd64.deb", stale),
        ("old Flatpak", "# Install\ndistrict-ai_1.2.2_x86_64.flatpak", stale),
        ("current series", "1.2.x (the current release)", None),
        ("old series", "1.1.x (the current release)", "README.md:1 supports 1.1.x as the current series"),
        ("no mention", "# Install", "README.md no longer names the current release"),
    ]
    failures = 0
    for label, text, expected in cases:
        errors = release_mention_errors("1.2.3", "README.md", text)
        if expected is None:
            ok = not errors
        else:
            ok = len(errors) == 1 and errors[0].startswith(expected)
        if not ok:
            print(f"FAIL {label}: expected {expected!r}, got {errors!r}", file=sys.stderr)
            failures += 1
    if failures:
        return 1
    print(f"self-test passed: {len(cases)} cases")
    return 0


def main(argv: list[str]) -> int:
    parser = argparse.ArgumentParser(
        prog="python3 scripts/check-version.py",
        description="Check that the workspace version is consistent.",
        allow_abbrev=False,
    )
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument(
        "--self-test", action="store_true", help="test release mentions without reading the tree"
    )
    mode.add_argument("tag", metavar="TAG", nargs="?", help="release tag, such as v0.1.0 or 0.1.0")
    args = parser.parse_args(argv[1:])
    if args.self_test:
        return self_test()
    tag = args.tag
    if tag is not None and tag.startswith("-"):
        parser.error(f"unrecognized argument: {tag}")

    version, members = workspace()
    errors: list[str] = []

    if not SEMVER.match(version):
        errors.append(f"Cargo.toml: {version!r} is not a semantic version")

    errors.extend(members_restating_a_version(members))

    dated_releases = changelog_releases()
    releases = [release for release, _ in dated_releases]
    dated = dict(dated_releases)
    latest = releases[0] if releases else None
    for release, date in dated_releases:
        if not SEMVER.match(release):
            errors.append(f"CHANGELOG.md: heading [{release}] is not a semantic version")
        if not DATE.match(date):
            errors.append(f"CHANGELOG.md: heading [{release}] needs its date, `- YYYY-MM-DD`")

    meta = metainfo_releases()
    print(f"  Cargo.toml    {version} ({len(members)} workspace members)")
    print(f"  CHANGELOG.md  {latest or '(no release yet)'}")
    print(f"  metainfo      {' '.join(meta[0]) if meta else '(no release)'}")
    shots = ElementTree.parse(METAINFO).getroot().findall("screenshots/screenshot/image")
    print(f"  screenshots   {len(shots)} linked")

    if latest is not None and latest != version:
        errors.append(
            f"CHANGELOG.md's newest release is {latest} but Cargo.toml says {version}"
        )

    errors.extend(metainfo_errors(version, dated))
    errors.extend(screenshot_errors(version))
    if latest is not None:
        for name in RELEASE_DOCS:
            text = (ROOT / name).read_text(encoding="utf-8")
            errors.extend(release_mention_errors(latest, name, text))

    if tag is not None:
        expected = tag[1:] if tag.startswith("v") else tag
        if expected != version:
            errors.append(f"the tree says {version} but the tag says {tag}")
        if expected not in releases:
            errors.append(f"CHANGELOG.md has no ## [{expected}] section for tag {tag}")

    if errors:
        print("", file=sys.stderr)
        for error in errors:
            print(f"ERROR: {error}", file=sys.stderr)
        return 1

    suffix = "" if tag is None else f" and tag {tag}"
    print(f"\nversion {version} is consistent across the workspace{suffix}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))

#!/usr/bin/env bash
# sync-version-from-tag.sh — make the release checkout's version match its tag.
#
# `env!("CARGO_PKG_VERSION")` is baked into the binary at compile time from
# Cargo.toml, so the manifest is the only source of truth for `luvus -V`. The
# tag drives asset names and the workflow trigger, but cannot change the version
# on its own. This script is the release workflow's guard: refuse a tag/manifest
# mismatch, and bring Cargo.lock back in step so `--locked` builds don't fail.
#
# Called by every job that builds the crate; each job gets a fresh checkout.
# Expects GITHUB_REF_NAME (the pushed tag, e.g. v0.14.4-alpha5).
set -euo pipefail

# Checkouts on Windows runners may use CRLF line endings.
read_line() { tr -d '\r' < "$1"; }

version="${GITHUB_REF_NAME#v}"
[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+([+-][0-9A-Za-z.-]+)?$ ]] || {
  printf 'tag %s is not a Cargo version (X.Y.Z with optional pre-release)\n' "$GITHUB_REF_NAME" >&2
  exit 1
}

manifest="$(read_line Cargo.toml | sed -nE 's/^version = "([^"]+)"/\1/p' | head -1)"
if [[ "$manifest" != "$version" ]]; then
  printf 'tag %s needs Cargo.toml version "%s", found "%s"\n' "$GITHUB_REF_NAME" "$version" "$manifest" >&2
  printf 'bump [package] version and commit it before tagging\n' >&2
  exit 1
fi

# Restrict the rewrite to the luvus package block; dependency versions are
# untouched. Pass the value through the environment instead of interpolating a
# ref name into Perl source.
export RELEASE_VERSION="$version"
perl -0pi -e 's/^(\[\[package\]\]\r?\nname = "luvus"\r?\nversion = ")[^"]+/${1}$ENV{RELEASE_VERSION}/m' Cargo.lock
grep -F -A2 'name = "luvus"' Cargo.lock | tr -d '\r' | grep -qxF "version = \"$version\"" || {
  printf 'failed to sync the luvus version in Cargo.lock\n' >&2
  exit 1
}
printf 'Cargo.toml and Cargo.lock are at %s\n' "$version"

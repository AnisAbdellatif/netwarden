#!/bin/sh
# Prints the version CI builds (needs full git history with tags): a v* tag's own; for a push to
# dev, the next patch above the latest stable tag as -beta.<run number>; nothing for anything else.
set -eu
case "${GITHUB_REF:-}" in
  refs/tags/v*)
    v=${GITHUB_REF_NAME#v}
    echo "$v" | grep -Eq '^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$' || { echo "bad tag $GITHUB_REF_NAME" >&2; exit 1; } ;;
  refs/heads/dev)
    last=$(git tag --list 'v[0-9]*.[0-9]*.[0-9]*' | grep -Ev -- - | sed 's/^v//' | sort -V | tail -n1 || true)
    last=${last:-$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n1)}
    IFS=. read -r a b c <<VER
$last
VER
    v="$a.$b.$((c + 1))-beta.${GITHUB_RUN_NUMBER:?}" ;;
  *) v= ;;
esac
echo "$v"

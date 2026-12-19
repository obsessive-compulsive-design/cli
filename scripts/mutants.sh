#!/bin/sh
# Every mutant of the workspace (STORIES.md US-165, §0.2 item 4): `cargo mutants` over
# all of it, which takes hours, and then every mutant that survived held against
# `tests/audit/survivors.txt`, the list of those that are explained. Exits 1 for a
# survivor the list does not explain, and for an explanation of a mutant that no longer
# survives. A mutant that runs out of time is caught (a test of it does not end), and is
# listed for a reader to see that it is one that cannot end and not one that is slow.
#
#   sh scripts/mutants.sh [output directory]
#       all of it, and then the survivors held against the list
#   sh scripts/mutants.sh <output directory> <k>/<n>
#       one part of n (`cargo mutants --shard`), and nothing held against the list:
#       what survived is in <output directory>/mutants.out/missed.txt
#   sh scripts/mutants.sh --check <missed.txt>...
#       the survivors of every part, together, held against the list
#
# `MUTANTS_TEST_MB` is the memory one test binary may hold (default 2048),
# `MUTANTS_ALL_MB` what the whole run may (default 8192), and `MUTANTS_TEST_SECONDS`
# how long one test binary may run (default 60; the slowest takes under 30 unmutated).
# Needs cargo-mutants on PATH (an external tool, not a crate dependency).
set -u

# A mutant is known by its file and what it does: the line it is on moves with every
# change above it. Two that do the same in one function are one to the list.
known() {
  sed -E 's/^([^:]+):[0-9]+:[0-9]+: /\1: /' | sort -u
}

# Holds the survivors on stdin against the list: fails for one it does not explain,
# and for an explanation of what did not survive.
check() {
  survived="$(known)"
  explained="$(grep -v -e '^#' -e '^ ' -e '^$' tests/audit/survivors.txt | known)"
  work="$(mktemp -d)"
  printf '%s\n' "$survived" | grep -v '^$' > "$work/survived"
  printf '%s\n' "$explained" | grep -v '^$' > "$work/explained"
  unexplained="$(comm -23 "$work/survived" "$work/explained")"
  stale="$(comm -13 "$work/survived" "$work/explained")"
  rm -r "$work"
  if [ -n "$unexplained" ]; then
    echo "survivors that tests/audit/survivors.txt does not explain:"
    echo "$unexplained"
  fi
  if [ -n "$stale" ]; then
    echo "explained in tests/audit/survivors.txt, and no survivors any more:"
    echo "$stale"
  fi
  [ -z "$unexplained" ] && [ -z "$stale" ]
}

if [ "${1:-}" = --check ]; then
  shift
  cat "$@" | check
  exit
fi

out="${1:-target/mutants-all}"
part="${2:-}"
mkdir -p "$out"
# One mutant at a time, and under `scripts/memory-guard.sh`: a mutant may turn a loop
# that ends into one that fills memory until its time is up, and the system has no
# limit of its own to give; or into one that never ends and fills nothing. A test
# that is killed for either fails, which catches the mutant, and sooner than the time
# of the whole run of tests would.
if [ -n "$part" ]; then
  cargo mutants --workspace --timeout 120 --jobs 1 --shard "$part" --output "$out" > "$out/run.log" 2>&1 &
else
  cargo mutants --workspace --timeout 120 --jobs 1 --output "$out" > "$out/run.log" 2>&1 &
fi
sh scripts/memory-guard.sh "$!" "${MUTANTS_TEST_MB:-2048}" "${MUTANTS_ALL_MB:-8192}" \
  "${MUTANTS_TEST_SECONDS:-60}" > "$out/guard.log"
wait
tail -1 "$out/run.log"
tail -1 "$out/guard.log"

if [ -s "$out/mutants.out/timeout.txt" ]; then
  echo "out of time, and so caught:"
  cat "$out/mutants.out/timeout.txt"
fi
if [ ! -f "$out/mutants.out/missed.txt" ]; then
  echo "cargo mutants wrote no list of survivors: see $out/run.log" >&2
  exit 2
fi
if [ -n "$part" ]; then
  echo "survived in part $part:"
  cat "$out/mutants.out/missed.txt"
  exit 0
fi
check < "$out/mutants.out/missed.txt"

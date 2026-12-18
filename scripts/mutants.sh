#!/bin/sh
# Every mutant of the workspace (STORIES.md US-165, §0.2 item 4): `cargo mutants` over
# all of it, which takes hours, and then every mutant that survived held against
# `tests/audit/survivors.txt`, the list of those that are explained. Exits 1 for a
# survivor the list does not explain, and for an explanation of a mutant that no longer
# survives. A mutant that runs out of time is caught (a test of it does not end), and is
# listed for a reader to see that it is one that cannot end and not one that is slow.
#
#   sh scripts/mutants.sh [output directory]
#
# `MUTANTS_TEST_MB` is the memory one test binary may hold (default 2048) and
# `MUTANTS_ALL_MB` what the whole run may (default 8192). Needs cargo-mutants on PATH
# (an external tool, not a crate dependency).
set -u

out="${1:-target/mutants-all}"
mkdir -p "$out"
# One mutant at a time, and under `scripts/memory-guard.sh`: a mutant may turn a loop
# that ends into one that fills memory until its time is up, and the system has no
# limit of its own to give. A test that is killed for it fails, which catches the
# mutant.
cargo mutants --workspace --timeout 120 --jobs 1 --output "$out" > "$out/run.log" 2>&1 &
sh scripts/memory-guard.sh "$!" "${MUTANTS_TEST_MB:-2048}" "${MUTANTS_ALL_MB:-8192}" > "$out/guard.log"
wait
tail -1 "$out/run.log"
tail -1 "$out/guard.log"

# A mutant is known by its file and what it does: the line it is on moves with every
# change above it. Two that do the same in one function are one to the list.
known() {
  sed -E 's/^([^:]+):[0-9]+:[0-9]+: /\1: /' | sort -u
}

if [ -s "$out/mutants.out/timeout.txt" ]; then
  echo "out of time, and so caught:"
  cat "$out/mutants.out/timeout.txt"
fi
known < "$out/mutants.out/missed.txt" > "$out/survived.txt"
grep -v -e '^#' -e '^ ' -e '^$' tests/audit/survivors.txt | known > "$out/explained.txt"

unexplained="$(comm -23 "$out/survived.txt" "$out/explained.txt")"
stale="$(comm -13 "$out/survived.txt" "$out/explained.txt")"
if [ -n "$unexplained" ]; then
  echo "survivors that tests/audit/survivors.txt does not explain:"
  echo "$unexplained"
fi
if [ -n "$stale" ]; then
  echo "explained in tests/audit/survivors.txt, and no survivors any more:"
  echo "$stale"
fi
[ -z "$unexplained" ] && [ -z "$stale" ]

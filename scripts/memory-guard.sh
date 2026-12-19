#!/bin/sh
# Holds a process and everything it starts to a memory limit, on a system that has
# none to give (macOS enforces neither `ulimit -v` nor `ulimit -d`). A mutant can turn
# a loop that ends into one that fills a list without end: one such test took 130 GB
# before its time limit ran out (STORIES.md US-165).
#
#   sh scripts/memory-guard.sh <pid> [megabytes for one test] [megabytes for all]
#                               [seconds for one test] [log of the run]
#
# Watches the descendants of <pid> four times a second until <pid> is gone. A test
# binary (a program under `target/*/deps/`) that holds more than the first limit
# (default 2048) is killed, which fails its test and so catches the mutant; when all
# the descendants together hold more than the second (default 8192), the largest test
# binary is killed. A test binary that has run for longer than the last limit is
# killed too, when there is one (default 0, which is none): a mutant can make a loop
# that never ends and fills nothing, and its test binary would otherwise run until
# the time of the whole run of tests is up. With the log of a `cargo mutants` run
# named, no test binary is killed for its time before the log says the unmutated
# baseline is done, and the limit is then that, or three times the longest a test
# binary ran in the baseline, whichever is more: a machine that is slower has more
# time. The compiler and the linker are never killed. Each kill is a line on stdout;
# the most that was ever held is the last line.
set -u

root="$1"
one=$(( ${2:-2048} * 1024 ))
all=$(( ${3:-8192} * 1024 ))
long="${4:-0}"
log="${5:-}"
most=0
# The longest a test binary has run while the baseline is not done, and whether it is.
longest=0
mutating=1
if [ -n "$log" ] && [ "$long" -gt 0 ]; then mutating=0; fi
limit="$long"

# A process that ended and that its parent has not asked after yet still has its number
# (a zombie, `Z`): `kill -0` finds it, and it is gone.
running() {
  case "$(ps -o stat= -p "$root" 2> /dev/null)" in
    "" | Z*) return 1 ;;
  esac
}

while running; do
  if [ "$mutating" -eq 0 ] && grep -q "Unmutated baseline" "$log" 2> /dev/null; then
    mutating=1
    if [ $(( longest * 3 )) -gt "$limit" ]; then limit=$(( longest * 3 )); fi
    echo "a test binary may run for $limit s (the longest of the baseline ran for $longest s)"
  fi
  if [ "$mutating" -eq 1 ]; then timed="$limit"; else timed=0; fi
  # The program is the first word of `args`: `comm` is the whole path on macOS, and
  # no more than the start of the name on Linux.
  found="$(ps -axo pid=,ppid=,rss=,etime=,args= | awk -v root="$root" -v one="$one" -v all="$all" -v long="$timed" '
    # How long a process has run, in seconds, from `[[days-]hours:]minutes:seconds`.
    function seconds(etime,    days, parts, count, total, at) {
      days = 0
      if (split(etime, parts, "-") == 2) { days = parts[1]; etime = parts[2] }
      count = split(etime, parts, ":")
      total = 0
      for (at = 1; at <= count; at++) { total = total * 60 + parts[at] }
      return days * 86400 + total
    }
    { parent[$1] = $2; held[$1] = $3; ran[$1] = seconds($4); name[$1] = $5 }
    END {
      total = 0; largest = 0; at = ""
      for (pid in parent) {
        up = pid
        while (up in parent && up != root && up != 1) { up = parent[up] }
        if (up != root || pid == root) { continue }
        total += held[pid]
        if (name[pid] !~ /\/deps\//) { continue }
        if (ran[pid] > longest) { longest = ran[pid] }
        if (held[pid] > one) { print "kill", pid, held[pid] }
        else if (long > 0 && ran[pid] > long) { print "stop", pid, ran[pid] }
        if (held[pid] > largest) { largest = held[pid]; at = pid }
      }
      if (total > all && at != "") { print "kill", at, held[at] }
      print "total", total
      print "longest", longest
    }')"
  echo "$found" | while read -r what pid held; do
    if [ "$what" = kill ]; then
      kill -9 "$pid" 2> /dev/null && echo "killed $pid holding $(( held / 1024 )) MB"
    elif [ "$what" = stop ]; then
      kill -9 "$pid" 2> /dev/null && echo "killed $pid running for $held s"
    fi
  done
  total="$(echo "$found" | awk '$1 == "total" { print $2 }')"
  if [ "${total:-0}" -gt "$most" ]; then most="$total"; fi
  ran="$(echo "$found" | awk '$1 == "longest" { print $2 }')"
  if [ "$mutating" -eq 0 ] && [ "${ran:-0}" -gt "$longest" ]; then longest="$ran"; fi
  sleep 0.25
done
echo "most held at once: $(( most / 1024 )) MB"

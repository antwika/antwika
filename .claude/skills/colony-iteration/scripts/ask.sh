#!/bin/bash
# Sends one command to a running colony session and prints its answer.
# Usage: ask.sh DIR COMMAND...
DIR=${1:?the session directory}
shift
before=$(grep -c '^»$' "$DIR/look.out")
echo "$*" >> "$DIR/look.in"
# `quit` ends the viewer, which answers nothing; stop the pipe's tail too.
# Only this session's: other sessions' viewers keep running.
if [ "$1" = quit ]; then
  sleep 1
  pkill -f "tail -n \+1 -f $DIR/look.in" 2>/dev/null
  exit 0
fi
waited=0
for _ in $(seq 1 12000); do
  [ "$(grep -c '^»$' "$DIR/look.out")" -gt "$before" ] && break
  # A viewer that panicked answers nothing more: say so and stop, rather
  # than wait twenty minutes (iteration 10's first run did, at a broken
  # conservation check).
  if grep -q "panicked at" "$DIR/look.out"; then
    grep -A2 "panicked at" "$DIR/look.out" >&2
    exit 1
  fi
  # Nor does one that was quit, by another ask or a stopped run: its
  # session.sh is gone (it lives through the build, and the viewer's
  # pipe). Before, a run whose viewer had been quit waited twenty
  # minutes on each question (iteration 11).
  if [ $(( ++waited % 50 )) = 0 ] && ! pgrep -f "session.sh $DIR\$" > /dev/null; then
    echo "the session in $DIR has stopped" >&2
    exit 1
  fi
  sleep 0.1
done
awk -v n="$before" 'BEGIN{c=0} /^»$/{c++; next} c==n' "$DIR/look.out"

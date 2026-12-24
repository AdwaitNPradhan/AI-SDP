#!/bin/sh
# Test double for the claude CLI. Reads and drops stdin, then replays a fixture.
#   FAKE_FIXTURE   file of stdout lines to print
#   FAKE_SEQ_DIR   folder of fixtures; each run claims the first (sorted) with an atomic mv
#   FAKE_DELAY     seconds to sleep after each line (default 0)
#   FAKE_STDERR    text printed to stderr at the end
#   FAKE_EXIT      exit code (default 0)
#   FAKE_ARGS_OUT  file that collects this run's args, one per line, then a "---" line
#   FAKE_STDIN_OUT file that collects this run's stdin, then a "---" line
#   FAKE_CWD_OUT   file that collects this run's working folder, one line per run
#   FAKE_RESET_IN  seconds from now that replace __RESET_AT__ in a fixture line (default 3)
# In a fixture, a line "#stderr <text>" goes to stderr and "#exit <n>" sets the exit code.
# Runs can be parallel: each record goes to a file of its own first, and then out in 1 append.
if [ -n "$FAKE_STDIN_OUT" ]; then
  { cat; printf -- '\n---\n'; } > "$FAKE_STDIN_OUT.$$"
  cat "$FAKE_STDIN_OUT.$$" >> "$FAKE_STDIN_OUT"
else
  cat > /dev/null
fi
if [ -n "$FAKE_ARGS_OUT" ]; then
  { for a in "$@"; do printf '%s\n' "$a"; done; printf -- '---\n'; } > "$FAKE_ARGS_OUT.$$"
  cat "$FAKE_ARGS_OUT.$$" >> "$FAKE_ARGS_OUT"
fi
if [ -n "$FAKE_CWD_OUT" ]; then pwd >> "$FAKE_CWD_OUT"; fi
fixture="$FAKE_FIXTURE"
if [ -n "$FAKE_SEQ_DIR" ]; then
  for f in $(ls "$FAKE_SEQ_DIR" | grep -v '\.taken$' | sort); do
    if mv "$FAKE_SEQ_DIR/$f" "$FAKE_SEQ_DIR/$f.taken" 2>/dev/null; then
      fixture="$FAKE_SEQ_DIR/$f.taken"
      break
    fi
  done
fi
if [ -n "$fixture" ] && [ -f "$fixture" ]; then
  while IFS= read -r line || [ -n "$line" ]; do
    case "$line" in
      "#stderr "*) printf '%s\n' "${line#\#stderr }" >&2; continue ;;
      "#exit "*) code="${line#\#exit }"; continue ;;
    esac
    case "$line" in
      *__RESET_AT__*) line=$(printf '%s' "$line" | sed "s/__RESET_AT__/$(( $(date +%s) + ${FAKE_RESET_IN:-3} ))/g") ;;
    esac
    printf '%s\n' "$line"
    if [ "${FAKE_DELAY:-0}" != "0" ]; then sleep "$FAKE_DELAY"; fi
  done < "$fixture"
fi
if [ -n "$FAKE_STDERR" ]; then printf '%s\n' "$FAKE_STDERR" >&2; fi
exit "${code:-${FAKE_EXIT:-0}}"

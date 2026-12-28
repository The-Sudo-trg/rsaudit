#!/bin/sh
# Stage 5. cases.txt lines: <repo path> <expected advisory ID, or "clean">
# Run from the project root. Measures scanner detection, not model accuracy.
hit=0; total=0; noise=0
while read -r repo id; do
  case "$repo" in ''|\#*) continue ;; esac
  out=$(cargo run -q -- scan "$repo" </dev/null) || { echo "ERROR $repo"; continue; }
  if [ "$id" = clean ]; then
    noise=$((noise + $(printf '%s' "$out" | grep -c '^\[')))
  else
    total=$((total + 1))
    if printf '%s' "$out" | grep -q "$id"; then hit=$((hit + 1)); else echo "MISS $id"; fi
  fi
done < eval/cases.txt
echo "detected $hit/$total, findings on clean repos: $noise"

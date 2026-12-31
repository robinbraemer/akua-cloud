#!/bin/sh
# Checks what a reader relies on: links and pictures, plain English, and the examples.
# The examples only run if akua is built (or AKUA names one). They get a cloud of their own in a throwaway folder. Mac only.
set -u
cd "$(dirname "$0")/.."
bad=0 ran=
fail() { echo "✗ $*"; bad=1; }

# Our own pages. cello/ has its own checks.
pages=$(git ls-files -co --exclude-standard '*.md' | grep -v '^cello/')
# A page without its code: there, brackets and German messages mean something else.
prose() { awk '/^ *```/ { code = !code; next } !code' "$1" | sed 's/``[^`]*`[^`]*`[^`]*``//g; s/`[^`]*`//g'; }
# The names GitHub gives to headings.
anchors() { awk '/^ *```/ { code = !code; next } !code && /^#+ /' "$1" | sed 's/^#* //; s/\[\([^]]*\)\]([^)]*)/\1/g' | tr 'A-Z ' 'a-z-' | sed 's/[^a-z0-9_-]//g'; }

for page in $pages; do
  [ -f "$page" ] || continue
  for link in $( { prose "$page" | grep -oE '\]\([^) ]+\)' | sed 's/^](//; s/)$//'
                   prose "$page" | sed -nE 's/^ *\[[^]]+\]: *<?([^ >]+).*/\1/p'
                   grep -oE '(src|srcset|href)="[^"]+"' "$page" | sed 's/^[a-z]*="//; s/"$//'; } | sort -u); do
    case $link in http://* | https://* | mailto:*) continue ;; esac
    path=${link%%#*}
    file=$page
    [ -z "$path" ] || file=$(dirname "$page")/$path
    [ -e "$file" ] || { fail "$page: $link does not exist"; continue; }
    case $link in *.md\#* | \#*) anchors "$file" | grep -qxF -- "${link#*#}" || fail "$page: no heading for $link" ;; esac
  done
done

for file in $pages $(git ls-files -co --exclude-standard examples scripts | grep -vE '\.(md|lock|svg)$|check\.sh$'); do
  [ -f "$file" ] || continue
  [ "$file" != LICENSE.md ] || continue   # The words of others, and a name.
  case $file in *.md) text=$(prose "$file") ;; *) text=$(cat "$file") ;; esac
  found=$(printf '%s\n' "$text" | grep -nwiE '[a-z]*(ä|ö|ü|ß)[a-z]*|und|nicht|oder|ist|wird|eine|einen|keine|für|mit|auf|das|dass' | head -3)
  [ -z "$found" ] || fail "$file: German? $found"
  ! grep -n '—' "$file" || fail "$file: use a short dash"
done

for folder in examples/*/; do
  for file in README.md index.js wrangler.jsonc; do [ -f "$folder$file" ] || fail "$folder$file is missing"; done
  grep -q "\"name\": \"$(basename "$folder")\"" "$folder/wrangler.jsonc" || fail "$folder: the app has another name than its folder"
done

akua=${AKUA:-akua/target/release/akua}
if [ -x "$akua" ]; then
  for command in up down deploy open invite reopen; do
    for option in $("$akua" $command --help | grep -oE '^ +(-., )?--[a-z-]+' | grep -oE '\--[a-z-]+$'); do
      [ "$option" = --help ] || grep -q -- "$option" docs/reference/commands.md || fail "docs/reference/commands.md: akua $command $option is missing"
    done
  done
fi
if [ -x "$akua" ] && [ "$(uname)" = Darwin ]; then
  ran=1
  AKUA_HOME=$(mktemp -d)
  export AKUA_HOME
  log=$AKUA_HOME.log opened=
  trap '[ -z "$opened" ] || kill "$opened"; "$akua" down > /dev/null; rm -rf "$AKUA_HOME" "$log"' EXIT
  trap 'exit 1' INT TERM
  port=${PORT:-4480}
  say() { curl -s -m 5 --retry 9 --retry-connrefused --retry-max-time 15 "$@"; }
  expect() { [ "$2" = "$3" ] || fail "$1 answered $2 instead of $3"; }
  "$akua" up > "$log" 2>&1 || fail "akua up: $(cat "$log")"
  # The service first, the others bind to it.
  for app in database $(ls -d examples/*/ | xargs -n 1 basename | grep -vx database); do
    "$akua" deploy "examples/$app" > "$log" 2>&1 || fail "$app: $(cat "$log")"
  done
  "$akua" open --no-browser --port "$port" > "$log" 2>&1 &
  opened=$!
  expect guestbook "$(say "http://guestbook.localhost:$port" -d Ada)" '["Ada"]'
  expect orders "$(say "http://orders.localhost:$port" -d "one cloud")" '[{"id":1,"item":"one cloud"}]'
  expect database "$(say "http://database.localhost:$port")" 'This service has no page. Bind to it.'
fi

[ -n "$ran" ] || echo "· The examples did NOT run. They need a Mac and a built akua: sh scripts/build.sh"
if [ $bad = 0 ]; then [ -n "$ran" ] && echo "✓ all good" || echo "✓ links and language are good"; fi
exit $bad

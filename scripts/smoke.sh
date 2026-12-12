#!/usr/bin/env bash
# Test the built guest in both hosts without touching the user's files.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cp plugin.wasm "$work/"
biome=$(command -v "${BIOME:-biome}")
dprint=$(command -v "${DPRINT:-dprint}")
[[ $biome = /* ]] || biome="$PWD/$biome"
[[ $dprint = /* ]] || dprint="$PWD/$dprint"
cd "$work"
hash=$(shasum -a 256 plugin.wasm | cut -d' ' -f1)
echo '{"plugins":[{"path":"./plugin.wasm","checksum":"'"$hash"'","options":{"indentWidth":2}}]}' > biome.json
echo '{"plugins":["./plugin.wasm"],"apex":{"indentWidth":2}}' > dprint.json
echo 'public class Demo{/** @return Nothing */void run(){System.debug(1);}}' >Demo.cls
echo 'trigger T on Account(before insert){for(Account a:Trigger.new){update a;}}' >T.trigger
echo 'list<Account> a=[select id,(select Id from Contacts) children from Account set options(honorEmptyStrings=:flag)];Object more=[select Id from Sample__dll set options :builder.build()];' >job.apex
echo "select id from Sample__dll set options(dataspace='default', honorEmptyStrings=true)" >accounts.soql
echo 'find {Ada} in all fields returning Contact(Id)' >names.sosl
files=(Demo.cls T.trigger job.apex accounts.soql names.sosl)
mkdir original
cp "${files[@]}" original/
"$biome" format --write "${files[@]}"
grep -F '  void run() {' Demo.cls
grep -F 'List<Account> a = [' job.apex
grep -F '(SELECT Id FROM Contacts) children' job.apex
grep -F 'SET OPTIONS (honorEmptyStrings = :flag)' job.apex
grep -F 'SET OPTIONS :builder.build()' job.apex
grep -F "SET OPTIONS (dataspace = 'default', honorEmptyStrings = TRUE)" accounts.soql
grep -F 'FIND {Ada}' names.sosl
"$biome" lint Demo.cls T.trigger > lint.txt 2>&1
grep -F 'noDebug' lint.txt
grep -F 'noInvalidApexDoc' lint.txt
grep -F 'noDmlInLoop' lint.txt
"$dprint" check "${files[@]}"
cp original/* .
"$dprint" fmt "${files[@]}"
"$biome" format "${files[@]}"

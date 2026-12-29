set -Eeu -o pipefail
trap 'echo "Failed at ${BASH_SOURCE[0]}:$LINENO: $BASH_COMMAND"' ERR
mirror=https://updates.berserkmc.workers.dev
export HOME="$PWD/r2-home"
mkdir -p "$HOME/Documents/BerserkMC/instances/Demo/.minecraft/saves"
save="$HOME/Documents/BerserkMC/instances/Demo/.minecraft/saves/check"
echo "keep" > "$save"

download() {
  echo "Downloading $name"
  test "$("$exe" --update)" = v0.1.17
  pending=$(find "$HOME" -name pending.json -type f)
  test -n "$pending"
  package="$(dirname "$pending")/$name"
  test -f "$package"
  test "$(digest "$package")" = "$expected"
  cmp "$exe" "$probe"
  echo "Verified release checksum and deferred install"
}

restart() {
  echo "Applying pending update on restart"
  local output
  output=$("$exe" --version)
  echo "$output"
  test "$(tail -n1 <<< "$output")" = "BerserkMC Rust 0.1.17"
  test ! -f "$package"
  test ! -f "$pending"
  test "$(cat "$save")" = keep
  test "$("$exe" --version)" = "BerserkMC Rust 0.1.17"
  output=$("$exe" --update)
  test -z "$output"
  test ! -f "$pending"
  echo "Restart, cleanup, data and no-op check passed"
}

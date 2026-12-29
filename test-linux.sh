source /r2/test-common.sh
probe=/r2/probe
digest() { sha256sum "$1" | cut -d' ' -f1; }
exe=/usr/bin/berserkmc
if [[ "$PLATFORM" == Debian ]]; then
  export DEBIAN_FRONTEND=noninteractive
  apt-get -qq update
  apt-get -yqq install --no-install-recommends dbus ca-certificates curl pkexec polkitd
  old=BerserkMC-Linux-amd64.deb
  curl -fsS --retry 3 "$mirror/v0.1.16/$old" -o "$old"
  test "$(digest "$old")" = 74adfc123e75edeca8a1ff76140fe209481f8759483b8e4d5ee5d22e87ea1ff8
  mkdir -p /usr/share/doc/berserkmc /usr/share/pixmaps /usr/share/applications
  apt-get -yqq install --no-install-recommends "./$old"
  name="$old"
  expected=dd766a8a69eedabee88124ac623e7d133dc205ee6e7afe1d44cf64ae1dabaedd
else
  test -f /etc/arch-release
  pacman -Syu --noconfirm --needed dbus polkit diffutils curl ca-certificates
  old=berserkmc-0.1.16-1-x86_64.pkg.tar.zst
  curl -fsS --retry 3 "$mirror/v0.1.16/$old" -o "$old"
  test "$(digest "$old")" = 0bde6902e622c1f7f9ab58abdc5c3f59e4c36a6c2bab007b6a7a1c7d6f9ed7c9
  pacman -U --noconfirm "./$old"
  name=berserkmc-0.1.17-1-x86_64.pkg.tar.zst
  expected=446ffd4956e0430845c3853aa892e7ffd172d7ee83dc5d9650b5eafff16ddcd1
fi
echo "Check old binary"
test "$("$exe" --version)" = "BerserkMC Rust 0.1.16"
install -m755 "$probe" "$exe"
download
mkdir -p /run/dbus
dbus-uuidgen --ensure
dbus-daemon --system --fork
if [[ "$PLATFORM" == Arch ]]; then
  daemon=$(pacman -Qlq polkit | grep '/polkitd
echo "Check refusal without an interactive authorization agent"
guest=$(mktemp -d)
chown nobody "$guest"
as_guest() { runuser -u nobody -- env HOME="$guest" "$exe" "$1"; }
test "$(as_guest --update)" = v0.1.17
if timeout 25 runuser -u nobody -- env HOME="$guest" "$exe" --version >refused.log 2>&1; then exit 1; fi
cat refused.log
grep -Fq 'Installation annulée ou refusée' refused.log
if grep -q 'Error getting authority' refused.log; then exit 1; fi
test -n "$(find "$guest" -name pending.json -type f)"
cmp "$exe" "$probe"
echo "Check authorized package installation as container root"
restart
grep -Fx 'Exec=/usr/bin/berserkmc' /usr/share/applications/berserkmc.desktop
if [[ "$PLATFORM" == Debian ]]; then
  test "$(dpkg-query -W -f='${Version}' berserkmc)" = 0.1.17
else
  test "$(pacman -Q berserkmc)" = "berserkmc 0.1.17-1"
fi
echo "Portable Linux"
exe="$HOME/portable/berserkmc"
mkdir -p "$HOME/portable"
install -m755 "$probe" "$exe"
name=BerserkMC-Linux-x86_64.tar.gz
expected=8059443b7a9f7748e87174366364c770f4cdca9e04b06efaff6fc929c2c752ec
download
restart
cmp "$exe" /usr/bin/berserkmc)
  "$daemon" > /tmp/polkit.log 2>&1 &
  pid=$!
  sleep 2
  kill -0 "$pid" || { cat /tmp/polkit.log; exit 1; }
fi
echo "Check refusal without an interactive authorization agent"
guest=$(mktemp -d)
chown nobody "$guest"
as_guest() { runuser -u nobody -- env HOME="$guest" "$exe" "$1"; }
test "$(as_guest --update)" = v0.1.17
if timeout 25 runuser -u nobody -- env HOME="$guest" "$exe" --version >refused.log 2>&1; then exit 1; fi
cat refused.log
grep -Fq 'Installation annulée ou refusée' refused.log
test -n "$(find "$guest" -name pending.json -type f)"
cmp "$exe" "$probe"
echo "Check authorized package installation as container root"
restart
grep -Fx 'Exec=/usr/bin/berserkmc' /usr/share/applications/berserkmc.desktop
if [[ "$PLATFORM" == Debian ]]; then
  test "$(dpkg-query -W -f='${Version}' berserkmc)" = 0.1.17
else
  test "$(pacman -Q berserkmc)" = "berserkmc 0.1.17-1"
fi
echo "Portable Linux"
exe="$HOME/portable/berserkmc"
mkdir -p "$HOME/portable"
install -m755 "$probe" "$exe"
name=BerserkMC-Linux-x86_64.tar.gz
expected=8059443b7a9f7748e87174366364c770f4cdca9e04b06efaff6fc929c2c752ec
download
restart
cmp "$exe" /usr/bin/berserkmc

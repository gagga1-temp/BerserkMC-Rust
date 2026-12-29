set -euo pipefail
uname -m
if [[ "$PLATFORM" == Apple ]]; then test "$(uname -m)" = arm64; else test "$(uname -m)" = x86_64; fi
export DYLD_FRAMEWORK_PATH="$QT_ROOT_DIR/lib"
test -d "$DYLD_FRAMEWORK_PATH/QtCore.framework"
source ./test-common.sh
digest() { shasum -a 256 "$1" | cut -d' ' -f1; }
probe="$PWD/probe"
name=BerserkMC-macOS-Universal.tar.gz
curl -fsS --retry 3 "$mirror/v0.1.16/$name" -o old.tgz
test "$(digest old.tgz)" = 7cc35b8d7ae99a39731e591409794da118041b50cd0df1adca592f632d832d99
tar -xzf old.tgz
app="$PWD/BerserkMC Test.app"
mv BerserkMC.app "$app"
exe="$app/Contents/MacOS/BerserkMC"
test "$("$exe" --version)" = "BerserkMC Rust 0.1.16"
mkdir -p "$app/Data"
echo retained > "$app/Data/check"
install -m755 "$probe" "$exe"
expected=c4cfb46457c65119f12bd2b2e72ae6bff4e6091c476d302fcd557c6fb6345b54
download
restart
lipo "$exe" -verify_arch x86_64 arm64
test "$(cat "$app/Data/check")" = retained
test ! -e "$app/Contents.berserk-update.tmp"
test "$(plutil -extract CFBundleVersion raw -o - "$app/Contents/Info.plist")" = 0.1.17

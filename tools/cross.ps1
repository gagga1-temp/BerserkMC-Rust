$work=(Resolve-Path ..).Path
$env:CC_x86_64_unknown_linux_gnu="$work\x86_64-linux-gnu.exe"
$env:AR_x86_64_unknown_linux_gnu="$work\zig-ar.exe"
$env:CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER=$env:CC_x86_64_unknown_linux_gnu
$env:CC_aarch64_apple_darwin="$work\aarch64-macos.exe"
$env:AR_aarch64_apple_darwin="$work\zig-ar.exe"
$env:CC_x86_64_apple_darwin="$work\x86_64-macos.exe"
$env:AR_x86_64_apple_darwin="$work\zig-ar.exe"
$env:CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS="--sysroot=$work\macroot"
$env:CARGO_TARGET_X86_64_APPLE_DARWIN_RUSTFLAGS=$env:CARGO_TARGET_AARCH64_APPLE_DARWIN_RUSTFLAGS

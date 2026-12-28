#!/bin/sh
# Type-checks and lints the Windows code on a Mac. It does not link, so it needs neither Visual
# Studio nor the Windows SDK. The toolchain is a separate copy and leaves the Homebrew one alone:
#
#   DAYSLEFT_WINRUST=<folder>   where it is kept, /tmp/winrust by default
set -eu
cd "$(dirname "$0")/.."
home="${DAYSLEFT_WINRUST:-/tmp/winrust}"
export RUSTUP_HOME="$home/rustup" CARGO_HOME="$home/cargo" CARGO_TARGET_DIR="$home/target"
export PATH="$home/bin:$home/cargo/bin:$PATH"
if [ ! -x "$home/cargo/bin/cargo" ]; then
    mkdir -p "$home"
    curl -sSf -o "$home/rustup-init" "https://static.rust-lang.org/rustup/dist/$(uname -m | sed s/arm64/aarch64/)-apple-darwin/rustup-init"
    chmod +x "$home/rustup-init"
    "$home/rustup-init" -y --no-modify-path --profile minimal -c clippy -t x86_64-pc-windows-msvc
fi
if [ ! -x "$home/bin/llvm-rc" ]; then
    # The build script compiles the icon with llvm-rc. Checking has no use for the result, so this
    # stand-in only creates the file it is asked for.
    mkdir -p "$home/bin"
    cat > "$home/bin/llvm-rc" <<'EOF'
#!/bin/sh
prev=""
for a in "$@"; do
    case "$prev" in /fo | /FO | -fo) : > "$a" ;; esac
    case "$a" in /fo?* | /FO?*) : > "${a#/[fF][oO]}" ;; esac
    prev="$a"
done
EOF
    chmod +x "$home/bin/llvm-rc"
fi
cargo clippy --workspace --all-targets --target x86_64-pc-windows-msvc "$@"

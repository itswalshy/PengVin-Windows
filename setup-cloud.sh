#!/usr/bin/env bash
# Debian 13 x86_64 cross tools. Run from the project directory.
set -euo pipefail
base=/workspace/toolchain
mkdir -p "$base/cache"
while read -r digest path; do
  deb="$base/cache/${path##*/}"
  if [ ! -f "$deb" ]; then
    curl -fLsS --retry 2 "https://deb.debian.org/debian/$path" -o "$deb.part"
    mv "$deb.part" "$deb"
  fi
  echo "$digest  $deb" | sha256sum -c -
  dpkg-deb -x "$deb" "$base"
done < debian.lock
for cmd in gcc cpp; do
  ln -sfn "x86_64-w64-mingw32-$cmd-posix" "$base/usr/bin/x86_64-w64-mingw32-$cmd"
done
export PATH="$HOME/.cargo/bin:$PATH"
if ! command -v rustup >/dev/null; then
  curl -fsSL https://sh.rustup.rs -o "$base/rustup.sh"
  sh "$base/rustup.sh" -y --profile minimal --default-toolchain none
fi
rustup toolchain install 1.100.1 --profile minimal --component clippy,rustfmt --target x86_64-pc-windows-gnu
source cloud-env.sh
spirv-val --version
cargo fetch --locked --target x86_64-pc-windows-gnu --target x86_64-unknown-linux-gnu

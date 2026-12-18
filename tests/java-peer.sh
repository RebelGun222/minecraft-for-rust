#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
fetch() {
  curl --proto '=https' --proto-redir '=https' -fsSL --retry 3 "$2" -o "$tmp/$1.jar"
  echo "$3  $tmp/$1.jar" | sha1sum -c -
}
if [[ -n "${MC_JAR:-}" ]]; then
  cp "$MC_JAR" "$tmp/client.jar"
else
  fetch client https://piston-data.mojang.com/v1/objects/c51ee711a01fe08367403248f57ab6be85b372ac/client.jar c51ee711a01fe08367403248f57ab6be85b372ac
fi
echo "32a48281531d930e37901a7dda4bfa945f4ad92cbd3bd00308bfcc63a52809a1  $tmp/client.jar" | sha256sum -c -
fetch guava https://libraries.minecraft.net/com/google/guava/guava/33.8.0-jre/guava-33.8.0-jre.jar bb3b79346325315062192205fa6636dd5873151f
fetch codec https://libraries.minecraft.net/commons-codec/commons-codec/1.23.0/commons-codec-1.23.0.jar 11adf2daaeb941e80599a3e8010d63aed995f509
javac -proc:none -cp "$tmp/*" -d "$tmp" tests/Peer.java
java -cp "$tmp:$tmp/*" Peer target/release/minecraft-rust
MC_JAR="$tmp/client.jar" LIBGL_ALWAYS_SOFTWARE=1 timeout 60 xvfb-run -a target/release/minecraft-rust --screenshot

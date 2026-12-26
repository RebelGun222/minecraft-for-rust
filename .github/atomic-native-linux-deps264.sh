#!/usr/bin/env bash
# The GitHub Ubuntu image already contains many of these tools. Treat an
# existing complete runtime exactly like a newly installed one. Never replace
# repositories or GPG settings, and do not silently skip the GUI suite.
set -euo pipefail
pkgs=(xvfb xdotool xauth imagemagick libgl1-mesa-dri ffmpeg)
commands=(Xvfb xvfb-run xdotool xauth import ffmpeg ffprobe)
missing=()
for p in "${pkgs[@]}"; do
  if ! dpkg-query -W -f='${db:Status-Abbrev}' "$p" 2>/dev/null | grep -q '^ii '; then
    missing+=("$p")
  fi
done
if [[ "${1:-}" == --inspect ]]; then
  printf 'Missing packages:'; printf ' %s' "${missing[@]}"; echo
  exit 0
fi
python -m pip install --disable-pip-version-check --timeout 20 --retries 2 Pillow==12.0.0
if (( ${#missing[@]} )); then
  printf 'Installing only missing native dependencies:'; printf ' %s' "${missing[@]}"; echo
  # First use the runner's current authenticated index. Refresh only if that
  # cannot serve the packages; avoid paying for unrelated apt sources on each run.
  options=(-o Acquire::Retries=2 -o Acquire::http::Timeout=20 -o Acquire::https::Timeout=20 -o DPkg::Lock::Timeout=40)
  if ! sudo -n timeout 190s apt-get "${options[@]}" install -y --no-install-recommends "${missing[@]}"; then
    sudo -n timeout 220s apt-get "${options[@]}" update -q
    sudo -n timeout 190s apt-get "${options[@]}" install -y --no-install-recommends "${missing[@]}"
  fi
fi
for c in "${commands[@]}"; do command -v "$c" >/dev/null || { echo "Missing $c after native setup" >&2; exit 1; }; done
test "$(dpkg-query -W -f='${db:Status-Abbrev}' libgl1-mesa-dri)" = 'ii '
python -c 'import PIL; assert PIL.__version__ == "12.0.0"'
echo 'Native input, display, screenshot, software rendering and capture tools present.'

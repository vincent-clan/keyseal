#!/usr/bin/env bash
# Removes the custom Finder icon Keyseal attached to .keyseal vault files.
# Usage: ./uninstall-desktop.sh [vault.keyseal ...]
# With no arguments, all *.keyseal files in ~/Documents/Keyseal are cleaned.
set -euo pipefail

shopt -s nullglob
if [ "$#" -gt 0 ]; then
  files=("$@")
else
  files=("$HOME/Documents/Keyseal"/*.keyseal)
fi

cleaned=0
for file in "${files[@]}"; do
  [ -f "$file" ] || continue
  # SetFile (Xcode command line tools) clears the custom-icon flag.
  if command -v SetFile >/dev/null 2>&1; then
    SetFile -a c "$file" >/dev/null 2>&1 || true
  else
    xattr -d com.apple.FinderInfo "$file" >/dev/null 2>&1 || true
  fi
  xattr -d com.apple.ResourceFork "$file" >/dev/null 2>&1 || true
  cleaned=$((cleaned + 1))
done

echo "已清理 ${cleaned} 个 Keyseal 保险库文件的自定义图标（保险库文件未删除）。"

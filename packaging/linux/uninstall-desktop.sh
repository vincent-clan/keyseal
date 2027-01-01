#!/usr/bin/env bash
# Removes the per-user .keyseal MIME type, icons and desktop entry registered
# by Keyseal. Vault files and config.json are left untouched.
set -euo pipefail

DATA_HOME="${XDG_DATA_HOME:-$HOME/.local/share}"
MIME_TYPE="application/x-keyseal-vault"

removed=0
for path in \
  "$DATA_HOME/mime/packages/keyseal.xml" \
  "$DATA_HOME/applications/keyseal.desktop" \
  "$DATA_HOME/icons/hicolor/scalable/mimetypes/$MIME_TYPE.svg"; do
  if [ -f "$path" ]; then
    rm -f "$path"
    removed=1
  fi
done

for size in 16 32 48 64 128 256; do
  for path in \
    "$DATA_HOME/icons/hicolor/${size}x${size}/mimetypes/$MIME_TYPE.png" \
    "$DATA_HOME/icons/hicolor/${size}x${size}/apps/keyseal.png"; do
    if [ -f "$path" ]; then
      rm -f "$path"
      removed=1
    fi
  done
done

if [ "$removed" -eq 1 ]; then
  if command -v update-mime-database >/dev/null 2>&1; then
    update-mime-database "$DATA_HOME/mime" >/dev/null 2>&1 || true
  fi
  if command -v update-desktop-database >/dev/null 2>&1; then
    update-desktop-database "$DATA_HOME/applications" >/dev/null 2>&1 || true
  fi
  if command -v gtk-update-icon-cache >/dev/null 2>&1; then
    gtk-update-icon-cache -f -t "$DATA_HOME/icons/hicolor" >/dev/null 2>&1 || true
  fi
fi

echo "已清理 Keyseal 的 .keyseal 文件类型与图标（保险库文件未删除）。"

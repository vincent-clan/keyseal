#!/bin/bash
# Removes the Keyseal native messaging host registration (Chrome, Edge,
# Chromium, Brave) and the installed binary. The vault
# (~/Library/Application Support/Keyseal/vault.keyseal) and browser extensions
# themselves are left untouched.
set -euo pipefail

HOST_NAME="com.keyseal.native"
INSTALL_ROOT="$HOME/Library/Application Support/Keyseal"
INSTALLED_BINARY="$INSTALL_ROOT/bin/keyseal-native-host"

# All browsers supported by the macOS installer: Chrome, Edge, Chromium, Brave.
BROWSER_DIRS="
$HOME/Library/Application Support/Google/Chrome
$HOME/Library/Application Support/Microsoft Edge
$HOME/Library/Application Support/Chromium
$HOME/Library/Application Support/BraveSoftware/Brave-Browser
"

printf '%s\n' "$BROWSER_DIRS" | while IFS= read -r browser_dir; do
    [ -n "$browser_dir" ] || continue
    manifest_path="$browser_dir/NativeMessagingHosts/$HOST_NAME.json"
    if [ -f "$manifest_path" ]; then
        rm -f "$manifest_path"
        echo "已移除 $manifest_path"
    fi
done

if [ -f "$INSTALLED_BINARY" ]; then
    rm -f "$INSTALLED_BINARY"
    echo "已移除 $INSTALLED_BINARY"
fi

# Only remove the bin directory when it is empty; never touch the vault or
# other Keyseal data under $INSTALL_ROOT.
if [ -d "$INSTALL_ROOT/bin" ]; then
    rmdir "$INSTALL_ROOT/bin" 2>/dev/null || true
fi

echo ""
echo "Keyseal 本地桥接注册已移除（保险库文件未受影响）。"
echo "请在对应浏览器的扩展管理页手动移除 Keyseal 扩展："
echo "  Chrome: chrome://extensions  Edge: edge://extensions"
echo "  Brave: brave://extensions    Chromium: chrome://extensions"

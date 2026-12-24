#!/bin/bash
# Installs the Keyseal native messaging host for Chrome, Edge and other
# Chromium-based browsers on macOS.
#
# No administrator rights are required: the host binary goes under
# ~/Library/Application Support/Keyseal/bin and the native-host manifests are
# written to each browser's user-level NativeMessagingHosts directory.
# The vault (~/Library/Application Support/Keyseal/vault.keyseal) is never
# touched by this script.
set -euo pipefail

CONFIGURATION="release"
HOST_NAME="com.keyseal.native"
EXPECTED_EXTENSION_ID="iomnddeakpgnkboildmogmldncidocfj"

usage() {
    cat <<'EOF'
用法: install-native-host.sh [--configuration release|debug]

选项:
  -c, --configuration <profile>  使用 target/<profile>/keyseal-native-host（默认 release）
  -h, --help                     显示本帮助

环境变量:
  KEYSEAL_NATIVE_HOST_BIN        直接指定要安装的 keyseal-native-host 可执行文件路径
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        -c|--configuration)
            if [ $# -lt 2 ]; then
                echo "错误：--configuration 需要一个参数 (debug 或 release)" >&2
                exit 2
            fi
            CONFIGURATION="$2"
            shift 2
            ;;
        -h|--help)
            usage
            exit 0
            ;;
        *)
            echo "错误：未知参数 $1" >&2
            usage >&2
            exit 2
            ;;
    esac
done

case "$CONFIGURATION" in
    debug|release) ;;
    *)
        echo "错误：--configuration 只能是 debug 或 release（收到：$CONFIGURATION）" >&2
        exit 2
        ;;
esac

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
REPO_ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

if [ -n "${KEYSEAL_NATIVE_HOST_BIN:-}" ]; then
    BINARY="$KEYSEAL_NATIVE_HOST_BIN"
else
    BINARY="$REPO_ROOT/target/$CONFIGURATION/keyseal-native-host"
fi
if [ ! -f "$BINARY" ]; then
    echo "找不到 $BINARY" >&2
    if [ "$CONFIGURATION" = "release" ]; then
        echo "请先在仓库根目录运行：cargo build --release -p keyseal-native-host" >&2
    else
        echo "请先在仓库根目录运行：cargo build -p keyseal-native-host" >&2
    fi
    exit 1
fi
if [ ! -x "$BINARY" ]; then
    echo "错误：$BINARY 不可执行" >&2
    exit 1
fi

EXTENSION_MANIFEST="$REPO_ROOT/browser-extension/manifest.json"
if [ ! -f "$EXTENSION_MANIFEST" ]; then
    echo "错误：找不到扩展清单 $EXTENSION_MANIFEST" >&2
    exit 1
fi

# Fixed extension ID = first 16 bytes of SHA-256 over the manifest "key",
# each nibble mapped 0-f -> a-p (same algorithm as packaging/windows).
compute_extension_id() {
    local manifest="$1" key hex id
    key="$(sed -n 's/.*"key"[[:space:]]*:[[:space:]]*"\([^"]*\)".*/\1/p' "$manifest" | head -n 1)"
    if [ -z "$key" ]; then
        return 1
    fi
    hex="$(printf '%s' "$key" | base64 -D 2>/dev/null | openssl dgst -sha256 -binary | od -An -tx1 | tr -d ' \n' | cut -c1-32)"
    if [ "${#hex}" -ne 32 ]; then
        return 1
    fi
    id="$(printf '%s' "$hex" | fold -w1 | tr '0123456789abcdef' 'abcdefghijklmnop' | tr -d '\n')"
    printf '%s' "$id"
}

EXTENSION_ID="$(compute_extension_id "$EXTENSION_MANIFEST" || true)"
if [ -z "$EXTENSION_ID" ]; then
    echo "错误：无法从 $EXTENSION_MANIFEST 的 key 计算扩展 ID" >&2
    exit 1
fi
if [ "$EXTENSION_ID" != "$EXPECTED_EXTENSION_ID" ]; then
    echo "警告：扩展 ID 为 $EXTENSION_ID，与 README 记录的 $EXPECTED_EXTENSION_ID 不一致；已以 manifest 计算值为准。" >&2
fi

json_escape() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

INSTALL_ROOT="$HOME/Library/Application Support/Keyseal"
BIN_DIR="$INSTALL_ROOT/bin"
INSTALLED_BINARY="$BIN_DIR/keyseal-native-host"

mkdir -p "$BIN_DIR"
install -m 0755 "$BINARY" "$INSTALLED_BINARY"

# Browser user-data directories on macOS. Chrome and Edge are required;
# Chromium and Brave are written as well so unpacked-extension testing works
# in any common Chromium build.
BROWSER_DIRS="
$HOME/Library/Application Support/Google/Chrome|Google Chrome
$HOME/Library/Application Support/Microsoft Edge|Microsoft Edge
$HOME/Library/Application Support/Chromium|Chromium
$HOME/Library/Application Support/BraveSoftware/Brave-Browser|Brave
"

INSTALLED_BINARY_JSON="$(json_escape "$INSTALLED_BINARY")"
MANIFEST_CONTENT="$(cat <<EOF
{
  "name": "$HOST_NAME",
  "description": "Keyseal local password vault bridge",
  "path": "$INSTALLED_BINARY_JSON",
  "type": "stdio",
  "allowed_origins": [
    "chrome-extension://$EXTENSION_ID/"
  ]
}
EOF
)"

INSTALLED_BROWSERS=""
SKIPPED_BROWSERS=""

while IFS='|' read -r browser_dir browser_name; do
    [ -n "$browser_dir" ] || continue
    host_dir="$browser_dir/NativeMessagingHosts"
    manifest_path="$host_dir/$HOST_NAME.json"
    if ! mkdir -p "$host_dir" 2>/dev/null || ! printf '%s\n' "$MANIFEST_CONTENT" > "$manifest_path" 2>/dev/null; then
        echo "  [跳过] ${browser_name}：无法写入 ${manifest_path}" >&2
        echo "         （浏览器的 Application Support 目录可能受 macOS 应用数据保护限制；" >&2
        echo "           请在系统「终端」中重新运行本脚本，或在安装该浏览器后重试）" >&2
        SKIPPED_BROWSERS="$SKIPPED_BROWSERS
$(printf '  %-16s %s/NativeMessagingHosts/%s.json（未写入）' "$browser_name" "$browser_dir" "$HOST_NAME")"
        continue
    fi
    INSTALLED_BROWSERS="$INSTALLED_BROWSERS
$(printf '  %-16s %s' "$browser_name" "$manifest_path")"
done <<< "$BROWSER_DIRS"

if [ -z "$INSTALLED_BROWSERS" ]; then
    echo "错误：没有为任何浏览器写入 native messaging manifest。" >&2
    exit 1
fi

echo ""
echo "Keyseal 本地桥接已安装 (macOS)"
echo "  扩展 ID  : $EXTENSION_ID"
echo "  主机程序 : $INSTALLED_BINARY"
echo "  主机清单 :$INSTALLED_BROWSERS"
if [ -n "$SKIPPED_BROWSERS" ]; then
    echo "  未写入   :$SKIPPED_BROWSERS"
fi
echo ""
echo "下一步："
echo "  1. 打开 chrome://extensions 或 edge://extensions"
echo "  2. 开启「开发者模式」->「加载已解压的扩展程序」"
echo "  3. 选择目录: $REPO_ROOT/browser-extension"
echo "  4. 先运行 Keyseal 桌面端创建保险库，再点击浏览器工具栏的 Keyseal 图标"
echo "  5. 更新扩展后请在扩展管理页点「重新加载」，并刷新目标页面"
echo ""
echo "卸载：$SCRIPT_DIR/uninstall-native-host.sh（不会删除保险库）"

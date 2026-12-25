#!/bin/bash
# Installs the Keyseal native messaging host for Chromium-based browsers on
# macOS: Google Chrome, Microsoft Edge, Chromium and Brave.
#
# No administrator rights are required: the host binary goes under
# ~/Library/Application Support/Keyseal/bin and the native-host manifest is
# written to each browser's user-level NativeMessagingHosts directory.
# The vault (~/Library/Application Support/Keyseal/vault.keyseal) is never
# touched by this script.
#
# macOS protects each browser's top-level Application Support directory.
# If a browser has never been launched, its directory may not exist and
# macOS may refuse to create it from a terminal. Launch the browser once,
# quit it, then re-run this script; the browser creates NativeMessagingHosts
# itself and the manifest can be written into it.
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

写入以下浏览器的用户级 NativeMessagingHosts manifest（各浏览器相互独立）：
  Google Chrome、Microsoft Edge、Chromium、Brave

提示：如果某个浏览器从未启动过，macOS 可能阻止脚本创建它的数据目录。
      请先启动一次该浏览器（例如打开空白窗口后退出），再重新运行本脚本。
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
        echo "错误：--configuration 只能是 debug 或 release（收到：${CONFIGURATION}）" >&2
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
    echo "警告：扩展 ID 为 ${EXTENSION_ID}，与 README 记录的 ${EXPECTED_EXTENSION_ID} 不一致；已以 manifest 计算值为准。" >&2
fi

json_escape() {
    printf '%s' "$1" | sed -e 's/\\/\\\\/g' -e 's/"/\\"/g'
}

INSTALL_ROOT="$HOME/Library/Application Support/Keyseal"
BIN_DIR="$INSTALL_ROOT/bin"
INSTALLED_BINARY="$BIN_DIR/keyseal-native-host"

mkdir -p "$BIN_DIR"
install -m 0755 "$BINARY" "$INSTALLED_BINARY"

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

# Browser user-data directories on macOS.
BROWSER_DIRS="
$HOME/Library/Application Support/Google/Chrome|Google Chrome|Google Chrome.app
$HOME/Library/Application Support/Microsoft Edge|Microsoft Edge|Microsoft Edge.app
$HOME/Library/Application Support/Chromium|Chromium|Chromium.app
$HOME/Library/Application Support/BraveSoftware/Brave-Browser|Brave|Brave Browser.app
"

echo ""
echo "Keyseal 本地桥接 (macOS)"
echo "  扩展 ID  : $EXTENSION_ID"
echo "  主机程序 : $INSTALLED_BINARY"
echo ""
echo "  NativeMessagingHosts manifest:"

WRITTEN=0
FAILED=0
while IFS='|' read -r browser_dir browser_name app_name; do
    [ -n "$browser_dir" ] || continue
    host_dir="$browser_dir/NativeMessagingHosts"
    manifest_path="$host_dir/$HOST_NAME.json"

    if ! mkdir -p "$host_dir" 2>/dev/null; then
        FAILED=$((FAILED + 1))
        echo "  [跳过] ${browser_name}：无法创建 ${host_dir}"
        if [ -d "/Applications/$app_name" ] || [ -d "$HOME/Applications/$app_name" ]; then
            echo "         已检测到 ${browser_name}；请先启动一次该浏览器（使其创建数据目录）后重新运行本脚本。"
        else
            echo "         未检测到 ${app_name}；安装并首次启动该浏览器后再运行本脚本。"
        fi
        continue
    fi

    if ! printf '%s\n' "$MANIFEST_CONTENT" > "$manifest_path" 2>/dev/null; then
        FAILED=$((FAILED + 1))
        echo "  [跳过] ${browser_name}：无法写入 ${manifest_path}（请检查目录权限后重试）"
        continue
    fi

    WRITTEN=$((WRITTEN + 1))
    printf '  [已写入] %-14s %s\n' "$browser_name" "$manifest_path"
done <<< "$BROWSER_DIRS"

echo ""
if [ "$WRITTEN" -eq 0 ]; then
    echo "错误：没有写入任何浏览器的 NativeMessagingHosts manifest。" >&2
    echo "      请确认浏览器已安装并至少启动过一次，然后在系统「终端」中重新运行本脚本。" >&2
    exit 1
fi
if [ "$FAILED" -gt 0 ]; then
    echo "提示：${FAILED} 个浏览器未写入 manifest（原因见上）。写入成功的浏览器可正常使用；"
    echo "      其余浏览器首次启动并退出后重新运行本脚本即可补写。"
    echo ""
fi

echo "下一步："
echo "  1. 打开对应浏览器的扩展管理页："
echo "     Chrome: chrome://extensions  Edge: edge://extensions"
echo "     Brave: brave://extensions    Chromium: chrome://extensions"
echo "  2. 开启「开发者模式」->「加载已解压的扩展程序」"
echo "  3. 选择目录: $REPO_ROOT/browser-extension"
echo "  4. 先运行 Keyseal 桌面端创建保险库，再点击工具栏的 Keyseal 图标"
echo "  5. 更新扩展后请在扩展管理页点「重新加载」，并刷新目标页面"
echo ""
echo "卸载：${SCRIPT_DIR}/uninstall-native-host.sh（不会删除保险库或浏览器扩展）"

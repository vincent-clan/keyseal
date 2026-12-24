#!/bin/bash
# Installs the Keyseal native messaging host for Google Chrome on macOS.
#
# macOS currently supports Google Chrome only. Microsoft Edge, Brave and
# Chromium are not adapted yet and this script does not write manifests for
# them (Windows keeps its Chrome/Edge/Chromium installer).
#
# No administrator rights are required: the host binary goes under
# ~/Library/Application Support/Keyseal/bin and the native-host manifest is
# written to Chrome's user-level NativeMessagingHosts directory.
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

说明:
  macOS 当前仅适配 Google Chrome；不会为 Microsoft Edge、Brave 或 Chromium 写入 manifest。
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

CHROME_HOST_DIR="$HOME/Library/Application Support/Google/Chrome/NativeMessagingHosts"
MANIFEST_PATH="$CHROME_HOST_DIR/$HOST_NAME.json"
INSTALL_ROOT="$HOME/Library/Application Support/Keyseal"
BIN_DIR="$INSTALL_ROOT/bin"
INSTALLED_BINARY="$BIN_DIR/keyseal-native-host"

if ! mkdir -p "$CHROME_HOST_DIR" 2>/dev/null; then
    echo "错误：无法创建 $CHROME_HOST_DIR" >&2
    echo "      macOS 可能限制了访问 Chrome 的 Application Support 目录。" >&2
    echo "      请确认已安装 Google Chrome，并在系统「终端」中重新运行本脚本。" >&2
    exit 1
fi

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

if ! printf '%s\n' "$MANIFEST_CONTENT" > "$MANIFEST_PATH" 2>/dev/null; then
    echo "错误：无法写入 $MANIFEST_PATH" >&2
    echo "      请在系统「终端」中重新运行本脚本，或检查 Chrome 目录权限。" >&2
    exit 1
fi

echo ""
echo "Keyseal 本地桥接已安装 (macOS · Google Chrome)"
echo "  扩展 ID  : $EXTENSION_ID"
echo "  主机程序 : $INSTALLED_BINARY"
echo "  主机清单 : $MANIFEST_PATH"
echo "  提示     : macOS 当前仅适配 Google Chrome；Edge / Brave / Chromium 暂不适配。"
echo ""
echo "下一步："
echo "  1. 打开 chrome://extensions"
echo "  2. 开启「开发者模式」->「加载已解压的扩展程序」"
echo "  3. 选择目录: $REPO_ROOT/browser-extension"
echo "  4. 先运行 Keyseal 桌面端创建保险库，再点击 Chrome 工具栏的 Keyseal 图标"
echo "  5. 更新扩展后请在扩展管理页点「重新加载」，并刷新目标页面"
echo ""
echo "卸载：$SCRIPT_DIR/uninstall-native-host.sh（不会删除保险库）"

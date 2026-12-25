# Native Host 协议

`keyseal-native-host` 实现 Chromium 系浏览器（Chrome / Edge / Brave / Chromium）的 Native Messaging 协议：

- 读取：stdin 上 **4 字节小端无符号长度** + 该长度的 UTF-8 JSON；
- 写入：stdout 上相同格式的 JSON 响应；
- 最大消息大小：1 MiB（超过会返回 `io` 错误并退出）；
- 每个请求包含 `id`、`method`、`params`；响应包含相同 `id`、`ok`，成功时包含 `result`，失败时包含 `error: { code, message }`。

## 保险库路径

native host 启动时解析保险库：

1. 若设置 `KEYSEAL_VAULT_PATH`，直接使用该文件；
2. 否则使用 `keyseal_core::storage::default_vault_path()`（受 `KEYSEAL_DATA_DIR` 影响）。

## 请求/响应示例

请求对象：

```json
{
  "id": 1,
  "method": "unlock",
  "params": { "master_password": "correct horse" }
}
```

成功响应：

```json
{
  "id": 1,
  "ok": true,
  "result": { "locked": false, "login_count": 2 }
}
```

失败响应：

```json
{
  "id": 2,
  "ok": false,
  "error": { "code": "locked", "message": "保险库已锁定，请先输入主密码" }
}
```

## 方法一览

### `ping`

- 参数：无
- 结果：字符串 `"pong"`

### `status`

- 参数：无
- 结果：
  ```json
  {
    "locked": true,
    "vault_path": "/path/to/vault.keyseal",
    "vault_exists": true
  }
  ```

### `unlock`

- 参数：`{ "master_password": string }`
- 结果：`{ "locked": false, "login_count": number }`
- 错误：`invalid_params`、`vault_not_found`、`invalid_password`、`unlock_failed`
- 说明：成功后把主密码和 mtime 保存在 native host 内存中。

### `lock`

- 参数：无
- 结果：`{ "locked": true }`
- 说明：丢弃内存中的会话与主密码。

### `find`

- 需要已解锁。
- 参数：
  - `url`：可选，当前页面 URL（只接受 http/https）；
  - `query`：可选，搜索词。非空时在整个保险库搜索，不受 `url` 限制。
- 结果：
  ```json
  {
    "locked": false,
    "filtered_by_url": true,
    "items": [
      {
        "id": "uuid",
        "title": "GitHub",
        "username": "alice@example.com",
        "url": "https://github.com/login",
        "has_password": true,
        "has_totp": true,
        "favorite": false,
        "url_matched": true
      }
    ]
  }
  ```
- 只返回可填充登录项（有密码或 TOTP），按匹配分数、收藏、标题、ID 排序，最多 100 项；**不返回密码**。
- 错误：`locked`。

### `get`

- 需要已解锁。
- 参数：`{ "id": "<item uuid>" }`
- 结果：
  ```json
  {
    "id": "uuid",
    "title": "GitHub",
    "username": "alice@example.com",
    "password": "secret",
    "url": "https://github.com/login",
    "has_password": true,
    "has_totp": true
  }
  ```
- 这是唯一返回密码的方法，由扩展弹窗的「填充」按钮直接触发。
- 错误：`invalid_params`、`locked`、`not_found`、`not_a_login`、`empty_password`。

### `totp`

- 需要已解锁。
- 参数：`{ "id": "<item uuid>" }`
- 结果：
  ```json
  {
    "item_id": "uuid",
    "title": "GitHub",
    "issuer": "GitHub",
    "account": "alice@example.com",
    "code": "123456",
    "pretty": "123 456",
    "remaining": 21,
    "period": 30,
    "digits": 6
  }
  ```
- 错误：`invalid_params`、`locked`、`not_found`、`no_totp`、`totp_failed`。

### `totp_for_url`

- 需要已解锁。
- 参数：`{ "url": "https://github.com/settings/security" }`
- 按当前页面域名匹配，返回匹配度最高（精确匹配优先、收藏优先）的 TOTP 条目，结果格式同 `totp`。
- 错误：`locked`、`not_found`、`no_totp`、`totp_failed`。

### `otp_available`

- 参数：`{ "url": "https://..." }`
- 结果：
  - 未解锁：`{ "locked": true, "available": false }`
  - 已解锁且匹配：`{ "locked": false, "available": true, "item_id": "...", "title": "...", "issuer": "...", "account": "..." }`
  - 已解锁但不匹配：`{ "locked": false, "available": false }`
- 不返回验证码或密钥。

### `passkey_list`

- 需要已解锁。
- 参数：`{ "rp_id": "example.com" }`
- 结果：
  ```json
  {
    "rp_id": "example.com",
    "items": [
      {
        "id": "uuid",
        "title": "Example Passkey",
        "rp_id": "example.com",
        "rp_name": "Example",
        "user_name": "alice@example.com",
        "user_display_name": "Alice",
        "credential_id_b64": "base64url",
        "last_used_at": 1700000000
      }
    ]
  }
  ```
- 按收藏、标题、ID 排序；不返回私钥。
- 错误：`invalid_params`、`locked`。

### `passkey_create`

- 需要已解锁。
- 参数：
  ```json
  {
    "rp_id": "example.com",
    "rp_name": "Example",
    "user_name": "alice@example.com",
    "user_display_name": "Alice",
    "title": "Example Passkey",
    "user_handle_b64": "base64url（可选）",
    "excluded_credential_ids": ["base64url"]
  }
  ```
- 结果：
  ```json
  {
    "id": "uuid",
    "title": "Example Passkey",
    "rp_id": "example.com",
    "credential_id_b64": "base64url",
    "user_handle_b64": "base64url",
    "public_key_spki_b64": "base64url",
    "auth_data_b64": "base64url",
    "attestation_object_b64": "base64url"
  }
  ```
- 生成 ES256 凭据、`none` attestation，保存到保险库并写盘。
- 错误：`invalid_params`、`locked`、`credential_exists`、`passkey_failed`、`save_failed`。

### `passkey_assert`

- 需要已解锁。
- 参数：
  ```json
  {
    "rp_id": "example.com",
    "client_data_hash": "base64url 32 字节",
    "user_verified": true,
    "credential_id": "base64url（可选）"
  }
  ```
- 结果：
  ```json
  {
    "credential_id_b64": "base64url",
    "user_handle_b64": "base64url",
    "authenticator_data_b64": "base64url",
    "signature_b64": "base64url（ES256 DER）",
    "sign_count": 2
  }
  ```
- 成功断言后递增签名计数、更新 `last_used_at` 并写盘。
- 错误：`invalid_params`、`locked`、`not_found`、`passkey_failed`、`save_failed`。

## 错误码

| code | 含义 |
| --- | --- |
| `invalid_request` | JSON 请求无法解析 |
| `io` | 读取/写入帧失败或消息过大 |
| `unknown_method` | 未知方法 |
| `invalid_params` | 参数缺失或格式错误 |
| `locked` | 保险库未解锁或会话因主密码变更失效 |
| `vault_not_found` | 找不到保险库文件 |
| `invalid_password` | 主密码错误或保险库损坏 |
| `unlock_failed` | 解锁时其它核心错误 |
| `not_found` | 条目/匹配项不存在 |
| `not_a_login` | 条目不是密码条目 |
| `empty_password` | 条目没有保存密码或验证码 |
| `no_totp` | 条目没有配置 TOTP |
| `totp_failed` | TOTP 计算失败 |
| `credential_exists` | excluded credential ID 已存在 |
| `passkey_failed` | Passkey 生成/签名失败 |
| `save_failed` | 保存保险库失败 |

## 站点匹配

`hosts_match(page, entry)` 规则：

- 两侧 host 解析后小写，并去掉开头 `www.`；
- `page == entry` 匹配；
- `page.ends_with("." + entry)` 或 `entry.ends_with("." + page)` 匹配；
- 因此 `login.github.com` 与 `github.com` 互相匹配，`evilgithub.com`、`github.com.evil.test` 不匹配；
- 页面 URL 仅接受 http/https；条目网站可以是完整 URL 或裸域名（自动补 `https://`）。

## 热刷新

每次读取操作（`find` / `get` / `totp` 等）前会检查保险库文件 mtime：

- 未变化：继续使用内存会话；
- 变化：用内存中的主密码重新打开保险库；
- 主密码已变更或文件损坏：锁定并返回 `locked`。

## 手动调试

可以用测试里的 `HostProcess` 思路，或写一个小脚本向 `keyseal-native-host` 的 stdin 写：

```text
[4 字节小端长度][JSON]
```

并读取 stdout 同样格式的响应。务必使用隔离的 `KEYSEAL_DATA_DIR`/`KEYSEAL_VAULT_PATH` 和测试保险库，不要向真实保险库发送调试请求。

协议集成测试见 `crates/keyseal-native-host/tests/protocol.rs`。

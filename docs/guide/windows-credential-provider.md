# Windows Credential Provider

Windows 没有统一的“浏览器密码填充 Provider”接口。Keyseal 在 Windows 上提供两种不同的能力：

1. **浏览器自动填充**：扩展 + `keyseal-native-host`，用于网页登录表单（见 [扩展与本机桥接安装](/guide/browser-extension)）；
2. **Windows Credential Provider**：用于 Windows 的 Credential UI 凭据提示窗口（本文）。

## 作用范围

Keyseal Credential Provider：

- 实现为 COM in-proc DLL：`keyseal_win_provider.dll`；
- 仅支持 `CPUS_CREDUI` 场景：应用调用 `CredUIPromptForWindowsCredentials` 时出现的凭据窗口；
- **不注册 Windows 登录/锁屏磁贴**，不会影响系统登录界面；
- 不用于浏览器网页表单；
- 需要管理员权限注册（写入 `Program Files` 与 `HKLM`）。

## 构建与安装

以**管理员身份**打开 64 位 PowerShell：

```powershell
cd C:\path\to\keyseal
cargo build --release -p keyseal-win-provider
powershell -ExecutionPolicy Bypass -File packaging\windows\install-credential-provider.ps1
```

安装脚本会：

- 复制 `target\release\keyseal_win_provider.dll` 到 `%ProgramFiles%\Keyseal\keyseal-win-provider.dll`；
- 注册 COM 类 `{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}`：
  - `HKLM\SOFTWARE\Classes\CLSID\{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}`
  - `InprocServer32` 指向 DLL，`ThreadingModel=Apartment`
- 注册 Credential Provider 发现项：
  - `HKLM\SOFTWARE\Microsoft\Windows\CurrentVersion\Authentication\Credential Providers\{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}`

如脚本提示不是管理员或不是 64 位 PowerShell，请更换终端后重试。

## 使用与验收

1. 先启动 Keyseal 桌面端，创建保险库并保存至少一个密码条目（网站、用户名、密码）；
2. 运行验收程序（普通 PowerShell 即可）：
   ```powershell
   cargo run --release -p keyseal-cred-demo
   ```
3. 系统 Credential UI 窗口出现；
4. 选择 Keyseal 磁贴；
5. 输入主密码，点击「解锁并读取保险库」；
6. 在登录项下拉框选择条目；
7. 点击「使用凭据」；
8. 验收程序会打印返回的用户名和密码，用于确认 `CredPackAuthenticationBufferW` / `CredUnPackAuthenticationBufferW` 往返正确。

### 磁贴字段

Provider 提供的字段包括：

- 筛选/状态文本；
- 主密码输入框；
- 命令链接「解锁并读取保险库」；
- 登录项下拉框；
- 用户名；
- 密码；
- 状态提示。

## 自动化测试

```powershell
cargo test -p keyseal-win-provider
```

测试覆盖：

- 单元测试：字段、解锁、错误密码、选择与 `GetSerialization`；
- 真实 DLL COM 集成测试：加载 DLL、`DllGetClassObject`、凭据序列化与解包。

> 由于注册系统 Provider 需要管理员权限，非管理员开发环境无法实际打开系统 CredUI 窗口；管理员安装后请按上节运行 `keyseal-cred-demo` 进行视觉验收。若 CredUI 未显示 Keyseal 磁贴，请确认安装脚本以管理员运行、系统为 64 位，并重启目标应用。

## 卸载

以管理员身份运行：

```powershell
powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-credential-provider.ps1
```

脚本会移除注册表项与安装的 DLL，不删除 Keyseal 保险库。

## 安全说明

- Provider 只在 Credential UI 场景提供磁贴；
- 不注册登录/锁屏磁贴，避免影响 Windows 登录；
- 主密码由用户在 Provider UI 输入，不会写入磁盘；
- 选中条目后使用 Windows `CredPackAuthenticationBufferW` 序列化凭据，由 Credential UI 交给调用方；
- 修改 CLSID 时需同步 `packaging\windows\*credential-provider.ps1` 与代码。

## 限制

- 不支持 Windows 登录、锁屏、改密场景；
- 不支持 Windows Hello / HPKE 解锁；
- 不是浏览器自动填充方案，网页表单请使用扩展；
- 仅 64 位实现。

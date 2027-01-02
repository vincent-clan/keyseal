# Keyseal

[English](README.md) | [简体中文](README.zh-CN.md)

> [!WARNING]
> In development.

A cross-platform local password manager built with Rust + egui, inspired by Apple's Passwords app: three-pane layout, locally encrypted vault, password generator, TOTP codes and recovery codes, passkeys, and secure notes. It also integrates **browser autofill**: a Manifest V3 extension (Chrome / Edge / Brave / Chromium) for passwords, TOTP codes and Passkey/WebAuthn, plus a native messaging host. Windows supports Chrome / Edge / Chromium and also ships a Windows Credential UI Credential Provider; macOS supports Chrome / Edge / Brave / Chromium (Chrome, Edge and Brave verified end-to-end; Chromium uses the same manifest layout).

> Current version: `0.1.0-alpha.1` (desktop on Windows / macOS / Linux; browser autofill on Windows (Chrome / Edge / Chromium) and macOS (Chrome / Edge / Brave / Chromium); Credential Provider on Windows only). Private repository: <https://github.com/vincent-clan/keyseal>
>
> Full documentation site (VitePress): see `docs/`. Local preview with Bun: `cd docs && bun install && bun run docs:dev`.

| Lock screen | Main window (passwords, TOTP, passkeys, secure notes) |
| --- | --- |
| ![Lock screen](docs/screenshots/en/lock-dark.png) | ![Main window](docs/screenshots/en/main-dark.png) |

Browser autofill (Windows: Chrome / Edge / Chromium; macOS: Chrome / Edge / Brave / Chromium + native host): password fill, live TOTP codes and the web passkey overlay.

| Extension popup (passwords + live TOTP) | Web passkey picker overlay |
| --- | --- |
| ![Browser autofill](docs/screenshots/en/browser-autofill.png) | ![Passkey overlay](docs/screenshots/en/passkey-overlay.png) |

## Features

### Passwords
- Create, edit, delete and favorite login entries: title, website, username, password, notes.
- Built-in password generator (length 8–64, configurable character classes); can also be opened standalone from the sidebar.
- Passwords are masked by default with a temporary reveal toggle; one-click copy for password / username / website.
- Search (title, username, URL, notes, issuer, account, passkey relying party, etc.) and category filters.

### Two-factor authentication (TOTP) and recovery codes
- Decode `otpauth://totp/...` from QR images (PNG / JPEG / WebP / BMP / GIF); also supports clipboard screenshots and manually pasted links/Base32 secrets.
- SHA1 / SHA256 / SHA512, 6 / 7 / 8 digits, 15 / 30 / 60 / 120 second periods; live codes and countdowns in the detail view and list.
- Recovery codes: paste site-provided recovery codes or generate 10 offline backup codes; reveal/hide, copy individually, or copy all.
- Show an entry's QR code to migrate it to a phone authenticator.

### Passkeys
- Generate real ES256 (P-256) WebAuthn credentials: random private key, credential ID, user handle, COSE public key, signature counter, discoverable/backup flags.
- Edit metadata, export `.passkey.json`, and validate on import (format version, private key vs. COSE public key consistency, duplicate credential IDs).
- The core library provides registration attestation (`registration_attestation`: `none` attestation, authData, SPKI public key) and assertion signing (`sign_assertion`).
- **Browser WebAuthn takeover**: when a page calls `navigator.credentials.create/get`, the extension shows a Keyseal consent dialog, completes passkey registration (saved into the current vault) and login assertions (signature counter persisted), and offers a "use system passkey" fallback. See "Password autofill → Passkey autofill" below.
- **Scope note**: not registered as a Windows/macOS system Passkey Provider; mobile native Passkey Providers are not implemented.

### Password autofill (Windows / macOS)

Browsers do not expose a unified "password fill provider" interface for web forms. The mechanism that actually fills login forms is the **browser extension + native messaging host**; Windows and macOS share the same extension and the same `com.keyseal.native` protocol. Windows additionally provides a **Credential Provider** for system sign-in/credential prompts (Windows only); macOS has no system Credential Provider and relies only on the browser extension + native host.

#### 1. Browser autofill (Windows: Chrome / Edge / Chromium; macOS: Chrome / Edge / Brave verified end-to-end; Chromium shares the same manifest layout)
Extension: `browser-extension/` (Manifest V3, fixed extension ID `iomnddeakpgnkboildmogmldncidocfj`); native host: `keyseal-native-host` / `keyseal-native-host.exe` (Rust, speaking Chrome Native Messaging's stdin/stdout length-prefixed JSON protocol).

**Capabilities**

| Capability | Trigger | Behavior |
| --- | --- | --- |
| Password fill | Click the Keyseal toolbar icon → "填充" (Fill) | Matches entries by the current tab's domain; fills username and password; dispatches `input`/`change` events |
| TOTP codes | Each popup row shows a live 6/7/8-digit code and countdown; "验证码" fills only the OTP; focusing an OTP field on the page shows a bottom-right "填充验证码" chip | Supports single OTP fields (`autocomplete="one-time-code"`, etc.) and 4–8 single-character split inputs; "Fill" also fills the page OTP if present |
| Passkey registration / login | Automatically opens the Keyseal dialog when the page calls WebAuthn (`navigator.credentials.create/get`) | Locked state asks for the master password first; registration creates and saves an ES256 passkey; login filters saved passkeys by `rpId`/`allowCredentials`, lets you pick one and signs; can fall back to the system passkey |

**Using password autofill**
1. Open the target login page and click the Keyseal icon in the browser toolbar.
2. Enter the master password to unlock (the unlocked session lasts until the browser closes, the extension reloads, or you lock manually).
3. The popup matches logins for the current domain automatically; you can also search the whole vault.
4. Click "填充" (Fill) on an entry → username and password are written into the top-level form; if the entry has TOTP configured and the page has an OTP field, the current code is filled too.

**Using TOTP autofill**
1. Add a TOTP secret to the entry in the desktop app (QR scan or manual `otpauth://` / Base32 paste) and set the website URL.
2. Open that website and click the Keyseal icon to unlock:
   - entry rows show the current code and remaining seconds (auto-refreshing on expiry);
   - "验证码" fills only the OTP field; "填充" fills password + page OTP together.
3. Standalone 2FA pages: focusing the OTP field shows a `Keyseal 验证码 / 填充验证码` chip at the bottom-right; click it to fill the current code without opening the popup. The chip only appears when the vault is unlocked and the current domain matches an entry with TOTP.
4. Split OTP inputs (e.g. six single-character boxes) are filled digit by digit.

**Using Passkey autofill**
1. Open a site that supports passkeys and click "register passkey" / "sign in with a passkey" (or let the site initiate the WebAuthn request).
2. The page shows the Keyseal dialog:
   - if the vault is locked: enter the master password, press Enter or click "解锁" (Unlock);
   - **register**: confirm the site and account, then click "创建通行密钥" (Create passkey) → the passkey is saved under the vault's "通行密钥" (Passkeys) category;
   - **login**: pick a saved passkey from the list (the first is selected by default) → click "使用所选通行密钥" (Use selected passkey);
   - click "使用系统通行密钥" (Use system passkey) to hand off to the browser authenticator; "取消" (Cancel) or Esc returns `NotAllowedError`.
3. On completion the page receives standard WebAuthn result objects (`PublicKeyCredential`, `clientDataJSON`, `attestationObject`, `signature`, `authenticatorData`, `userHandle`, SPKI public key, etc.) that real sites can verify.

**How it works and security boundaries**
- `page.js` runs in the page's main world at `document_start` and intercepts `navigator.credentials.create/get`, forwarding only serialized WebAuthn options via `postMessage` to `bridge.js` in the isolated world. `bridge.js` collects the master password and user confirmation in a dialog inside a closed shadow root, so page scripts cannot read the master password input.
- The extension validates that `rpId` equals the current page host or a suffix parent (`sub.example.com` may use `example.com`; `evil-example.com` may not); the background worker re-validates against `sender.url`. Content scripts may only call whitelisted methods (unlock, passkey list/create/assert, TOTP queries) and cannot access vault search or password-fetching APIs.
- Passwords/codes are only read for a specific entry ID or domain after an explicit user click on "Fill" / "Code" / the chip; the popup and chip never display passwords.
- Passkey signature counters and `last_used_at` are written back to the encrypted vault. After the desktop app modifies the vault, the native host detects the file mtime and re-decrypts; a master password change forces a re-unlock.
- Site matching: `github.com` and `login.github.com` match each other; boundary bypasses such as `evilgithub.com` and `github.com.evil.test` are rejected.
- Permissions: `nativeMessaging`, `scripting`, and `http://*/*` / `https://*/*` host permissions. Content scripts only run on top-level http/https pages (`page.js` main-world WebAuthn interception, `bridge.js` isolated-world dialogs, `content.js` isolated-world filling and TOTP chip).

**Installation (Windows, no administrator required)**

```powershell
cd C:\Users\mermingren\Documents\keyseal
cargo build --release -p keyseal-native-host
powershell -ExecutionPolicy Bypass -File packaging\windows\install-native-host.ps1
```

Then open the extensions page in the target browser (`chrome://extensions` in Chrome or Chromium, `edge://extensions` in Edge, `brave://extensions` in Brave):
1. Enable Developer mode.
2. Click "Load unpacked" and select the `browser-extension` directory.
3. Start the desktop `keyseal` app first to create a vault and save at least one password entry (with a website URL such as `https://github.com`); add a TOTP code to that entry if needed; passkeys can be created in the desktop app or during web registration.
4. Open the target login page and verify password, TOTP and passkey flows above. After updating extension files, click "Reload" on the extensions page and refresh the target page (`page.js`/`bridge.js` are injected at document start).

Uninstall the bridge: `powershell -ExecutionPolicy Bypass -File packaging\windows\uninstall-native-host.ps1`, then remove the extension from the extensions page.

**Installation (macOS, no administrator required)**

```bash
cd ~/keyseal
cargo build --release -p keyseal-native-host
./packaging/macos/install-native-host.sh
```

The script installs the executable to `~/Library/Application Support/Keyseal/bin/keyseal-native-host` (`chmod +x`), computes the fixed extension ID from the `key` in `browser-extension/manifest.json` (same algorithm as the Windows script), and writes each browser's native messaging manifest (`name: "com.keyseal.native"`, `type: "stdio"`, `allowed_origins: ["chrome-extension://iomnddeakpgnkboildmogmldncidocfj/"]`, `path` pointing to the installed binary). A browser whose data directory is not ready yet is skipped with a hint and does not block the others:

- Google Chrome: `~/Library/Application Support/Google/Chrome/NativeMessagingHosts/com.keyseal.native.json`
- Microsoft Edge: `~/Library/Application Support/Microsoft Edge/NativeMessagingHosts/com.keyseal.native.json`
- Chromium: `~/Library/Application Support/Chromium/NativeMessagingHosts/com.keyseal.native.json`
- Brave: `~/Library/Application Support/BraveSoftware/Brave-Browser/NativeMessagingHosts/com.keyseal.native.json`

Optional arguments: `--configuration debug` uses `target/debug/keyseal-native-host` (default: `release`); the `KEYSEAL_NATIVE_HOST_BIN=/path/to/keyseal-native-host` environment variable overrides the binary.

> macOS notes:
> - Supported browsers on macOS: **Google Chrome, Microsoft Edge, Chromium and Brave** (macOS arm64 end-to-end verified with Edge 159 and Brave 1.101; Chrome verified with Chrome for Testing 159 using the same manifest content; Chromium uses the same layout and was not browser-tested here). Windows keeps Chrome / Edge / Chromium support; Linux currently has no installer script.
> - Run the installer in the system Terminal. macOS app-data protection may refuse to create a browser's top-level `~/Library/Application Support/<Browser>` directory from a terminal when the browser has never been launched. Launch each target browser once (open a window, then quit) so it creates its data directory; the installer then writes the manifest. Browsers that still cannot be written are skipped individually with a message — rerun the installer after first launching them.
> - The installer only writes the native host binary and browser manifests; it never touches `~/Documents/Keyseal/vault.keyseal`.
> - Load the extension from the target browser's extensions page (Chrome/Chromium: `chrome://extensions`, Edge: `edge://extensions`, Brave: `brave://extensions`) → enable Developer mode → "Load unpacked" → select the repository's `browser-extension` directory. Confirm the extension ID is `iomnddeakpgnkboildmogmldncidocfj`.
> - Branded Chrome/Edge 137+ ignore the `--load-extension` command-line switch; for acceptance, use "Load unpacked" on the extensions page (automated end-to-end testing used Chrome for Testing 159, Edge 159 and Brave 1.101 with isolated profiles and the `--load-extension` / feature-flag override).

Uninstall the macOS bridge: `./packaging/macos/uninstall-native-host.sh`. It removes the four manifests above and `~/Library/Application Support/Keyseal/bin/keyseal-native-host` (and the `bin` directory if empty) without deleting the vault or the extension; then remove the extension from the extensions page.

**Current limitations**
- Top-level pages only; login forms inside iframes and cross-origin iframe WebAuthn requests are not handled yet.
- Firefox is not supported (depends on Chrome/Edge Manifest V3 `nativeMessaging` and `world: "MAIN"` content scripts).
- Browser installer coverage: Windows covers Chrome / Edge / Chromium (the Windows script does not register Brave); macOS covers Chrome / Edge / Brave / Chromium; Linux currently has no native host installer script.
- Passkeys support ES256 (alg `-7`) only; if a page's `pubKeyCredParams` does not include `-7`, `NotSupportedError` is returned.
- Passive passkey autofill with `mediation: "conditional"` is not taken over yet and is returned to the browser; only explicit `create/get` calls are handled.
- WebAuthn extensions (PRF, largeBlob, etc.) are not supported; `userVerification` is treated as verified after the user unlocks/confirms.
- The TOTP chip does not appear while the vault is locked; unlock via the toolbar popup or the passkey dialog first.
- Reloading the extension, closing the browser, or a service worker restart ends the native host session; the master password must be entered again.

#### 2. Windows Credential Provider (Credential UI, requires administrator registration)
- Implementation: `crates/keyseal-win-provider` (COM in-proc DLL, `keyseal_win_provider.dll`).
- Only supports `CPUS_CREDUI` (the credential window shown when an app calls `CredUIPromptForWindowsCredentials`); **does not register a Windows sign-in/lock-screen tile**, to avoid affecting system sign-in.
- Tile fields: filter, master password, command link "Unlock and read vault", login dropdown, username, password, status.
- After selecting an entry, credentials are serialized with Windows `CredPackAuthenticationBufferW` and handed to the caller by Credential UI.
- Registration (administrator PowerShell):

```powershell
cargo build --release -p keyseal-win-provider
powershell -ExecutionPolicy Bypass -File packaging\windows\install-credential-provider.ps1
```

Verification (normal PowerShell is enough):

```powershell
cargo run --release -p keyseal-cred-demo
```

In the credential window, choose the Keyseal tile → enter the master password → click "Unlock and read vault" → choose a login entry → click "Use credentials"; the test program prints the returned username and password.
- **Verification note**: the session used for development was not an administrator, so the HKLM provider could not be registered and the system CredUI window could not be visually verified. Real DLL-load tests verified `DllGetClassObject`, fields, unlock, wrong password, dropdown selection, `GetSerialization`, and `CredUnPackAuthenticationBufferW` unpacking to the correct username/password. The administrator registration script is provided; if the tile does not show in system CredUI, run the installer from an administrator PowerShell and restart the target app.
- Uninstall: `packaging\windows\uninstall-credential-provider.ps1` (administrator).
- This provider does not handle Windows sign-in/lock-screen/password-change flows and is not used for browser web forms.

### Vault and security
- The master password derives a 256-bit key via **Argon2id** (19 MiB, 2 iterations, 1 lane, 16-byte random salt); data is encrypted with **XChaCha20-Poly1305** (24-byte random nonce).
- Atomic writes (temp file + `sync_all` + replace), `0600` permissions on Unix; wrong master password and tampered ciphertext fail uniformly.
- Derived keys use `Zeroizing`; wiped on lock/exit; clipboard auto-clear (only if the clipboard still holds the copied value); idle auto-lock.
- No cloud sync, telemetry or background networking; the browser extension only talks to the local `com.keyseal.native` process. The only optional network request is **Settings → Software update → Check for updates**, which queries the GitHub Releases API and never uploads vault data or the master password.
- App name and identifiers were renamed: data directory, environment variables and vault extensions are all Keyseal (old `Passwords` data is not migrated automatically).
- Borderless custom window chrome with minimize, maximize/restore and close buttons (drag the title bar to move, double-click it to toggle maximize).
- System tray: closing the window hides it to the tray instead of quitting; the tray menu can show the window, lock the vault or quit Keyseal (Windows/Linux left-click restores, right-click opens the menu; macOS uses a monochrome menu-bar template icon and quits via the tray menu, Dock → Quit or ⌘Q; on Linux Wayland closing quits because the protocol does not allow hiding windows). Idle auto-lock and clipboard clearing keep working while the window is hidden.

### Software updates
- Built-in update check against GitHub Releases; no separate update server and no automatic download/install.
- **Stable** channel (default) only considers plain release tags such as `v0.2.0`; **Beta** also considers pre-releases whose tag contains `alpha` or `beta` (draft releases are always ignored).
- Open **Settings → Software update**, pick the channel, click **Check for updates**; results show the new version, release name, publish time, notes excerpt and a link to the GitHub Release page.
- Because `vincent-clan/keyseal` is private, set `KEYSEAL_GITHUB_TOKEN` (a token with `Contents: Read`) before launching the app. The token is read from the environment only and never stored in the vault or `config.json`. A public repository needs no token.
- Version comparison follows SemVer precedence and is covered by unit tests in `crates/keyseal-desktop/src/update.rs`.

### Interface language
- **Settings → Appearance → Language** switches between 简体中文 and English; saved to `config.json` (`language`). The browser extension follows the browser UI language (`_locales/en`, `_locales/zh_CN`). English screenshots in this README were captured from the English UI.

### Typical clipboard QR workflow
1. Take a screenshot containing the QR code.
2. Open "添加验证码" (Add code) → "从剪贴板识别" (Read from clipboard).
3. Verify issuer, account, digits and period, then save; recovery codes can be pasted directly.

## Quick start

Requirements: Rust **1.95+** (eframe 0.38 MSRV) and Cargo.

```bash
cd keyseal

# Development run
cargo run -p keyseal-desktop

# Recommended: release build
cargo run --release -p keyseal-desktop
```

On Windows, an existing release binary can be run directly:

```powershell
.\target\release\keyseal.exe
```

macOS (verified on arm64):

```bash
cargo build --release -p keyseal-desktop
./target/release/keyseal
# or: cargo run --release -p keyseal-desktop
```

First launch guides you through creating a master password. The vault is stored by default at `~/Documents/Keyseal/vault.keyseal` (mode `0600`). Browser autofill additionally requires running `packaging/macos/install-native-host.sh` above and loading the extension.

Linux requires additional desktop development libraries (Debian/Ubuntu example):

```bash
sudo apt-get install -y build-essential pkg-config libxkbcommon-dev libwayland-dev \
  libx11-dev libxcb1-dev libxrandr-dev libxi-dev libxcursor-dev libgtk-3-dev \
  libudev-dev
```

macOS requires Xcode Command Line Tools (verified on macOS arm64 + Xcode with Rust 1.100.1 installed via rustup); Windows requires MSVC Build Tools.

### Vault location

| Platform | Default path |
| --- | --- |
| Windows | `%USERPROFILE%\Documents\Keyseal\vault.keyseal` |
| macOS | `~/Documents/Keyseal/vault.keyseal` |
| Linux | `~/Documents/Keyseal/vault.keyseal` |

- The `KEYSEAL_DATA_DIR` environment variable overrides the data directory (portable mode / isolated testing).
- You can also click "Open another vault…" on the lock screen or "Change save location…" when creating a vault.
- To move a vault to another computer: unlock it, use "Settings → Export vault file…", then click "Import vault…" on the target computer's lock screen and enter the same master password.
- UI preferences are stored in `config.json` in the same directory (theme and last vault path only, no secrets).
- The master password cannot be recovered; keep backups via "Settings → Export vault file".

## Acceptance path

1. **Desktop**: on first launch create a master password (at least 8 characters); add a password entry with a website (e.g. `https://github.com`), username and password; verify the generator, copy, 30-second clipboard clear, TOTP QR code, passkey export/import, vault file export/import, theme switching, master password change, and persistence across restarts.
2. **Browser autofill (password / TOTP / passkey)**: install the native host as above, load `browser-extension` in the target browser (Windows: Chrome / Edge / Chromium; macOS: Chrome / Edge / Brave / Chromium) and refresh the target page:
   - Password: click the extension icon → enter the master password → click "Fill" on an entry; verify username and password are written into the login form; also verify wrong-password messaging, domain matching, whole-vault search, manual lock, and re-unlock.
   - TOTP: the entry needs a TOTP secret and website URL. Verify the popup shows live codes and countdowns, "Code" fills only the OTP, "Fill" fills password + page OTP, and focusing the OTP field shows the bottom-right chip which fills single or 6-box split inputs.
   - Passkey: click register and login on a test page or real site; the locked state asks for the master password first; after registration verify the vault gains a passkey entry; on login pick the passkey and confirm the site verifies it (signature can be verified in browser or server-side). Testing used a real WebAuthn page to verify: `instanceof PublicKeyCredential`, `fmt: "none"` attestation, rpIdHash, SPKI public key, ES256 assertion signature verification, userHandle, signature counter increment, and dialog selection.
3. **Windows Credential Provider (administrator environment required)**: run the installer and verify Credential UI with `keyseal-cred-demo`; without administrator rights you can verify the DLL COM interfaces and serialization with `cargo test -p keyseal-win-provider`.

**macOS acceptance steps (verified on macOS arm64 for this delivery)**

1. Desktop: `cargo build --release -p keyseal-desktop && ./target/release/keyseal` (or `cargo run --release -p keyseal-desktop`).
   - On first launch enter a master password of at least 8 characters to create the vault; confirm `~/Documents/Keyseal/vault.keyseal` is created (mode `0600`).
   - If no external login site is reachable, start the bundled local acceptance page: `python3 -m http.server 8123 --bind 127.0.0.1 --directory packaging/macos`, then open `http://localhost:8123/acceptance-test.html`.
   - Add a password entry (website `http://localhost:8123` or a real site), add TOTP (`otpauth://` link or QR image) and recovery codes, create a passkey (relying party ID `localhost` or a real domain), and try the password generator and theme switching.
   - Click "Copy password", confirm the clipboard is written, and after the configured 30 seconds confirm the clipboard is cleared.
   - Quit and restart the app: a wrong master password should fail; after unlocking with the correct master password confirm entries, live TOTP codes and recovery codes are still present; after a browser login assertion, the passkey signature counter should increment.
2. Browser bridge:
   ```bash
   cargo build --release -p keyseal-native-host
   ./packaging/macos/install-native-host.sh
   ```
   Open the target browser's extensions page (Chrome/Chromium: `chrome://extensions`, Edge: `edge://extensions`, Brave: `brave://extensions`) and load `browser-extension`; confirm the extension ID is `iomnddeakpgnkboildmogmldncidocfj`. Launch Edge/Brave at least once before running the installer so their `Application Support` directories exist.
3. Browser autofill: open a matching site (local acceptance page `http://localhost:8123/acceptance-test.html` or a real site) and click the Keyseal toolbar icon:
   - In the locked state, enter the master password to unlock (wrong password must show an error).
   - The popup shows entries for the current domain with live TOTP codes; "Fill" must write username, password and the page OTP field together; "Code" must fill only the OTP.
   - Focus the page OTP field; the bottom-right "Fill verification code" chip must appear and fill the current code on click.
   - On a WebAuthn-capable page click register/login: the passkey dialog (closed shadow root) must appear; registration adds a passkey to the vault; login returns a `PublicKeyCredential` whose signature the site can verify. A forged `rp.id` (e.g. `evil.example`) must return `SecurityError` without showing a dialog.
4. Uninstall: `./packaging/macos/uninstall-native-host.sh`; confirm the manifests under `Google/Chrome`, `Microsoft Edge`, `Chromium` and `BraveSoftware/Brave-Browser` (`NativeMessagingHosts/com.keyseal.native.json`) and the installed binary are removed while the vault remains.

Automated checks:

```bash
cargo test -p keyseal-core          # 26 tests: Argon2/vault roundtrip/tamper detection/password change/RFC 6238/QR/passkeys (incl. attestation and SPKI)/generator
cargo test -p keyseal-native-host   # 7 tests: URL matching + native messaging protocol (unlock/search/get/TOTP/passkey register+assert/lock/hot reload)
cargo test -p keyseal-win-provider  # 3 unit tests + 1 real DLL COM integration test (Windows only)
cargo check --workspace             # passes on macOS arm64 and Windows; the Windows Credential Provider crate is an empty lib on non-Windows
cargo build -p keyseal-desktop -p keyseal-native-host
```

## Security model and limitations

**What it protects against**
- Vault files copied or stolen offline cannot be read without the master password; tampered ciphertext or KDF parameters fail decryption.
- Passwords/codes/recovery codes on the clipboard are cleared after the configured time (only if not replaced by other content).
- Idle auto-lock wipes derived keys on lock.
- The browser bridge process ends its session when the browser exits; the popup never displays passwords and fetches a single credential by entry ID only when the user clicks Fill; logs never record the master password or passwords.
- The passkey dialog lives in a closed shadow root so page scripts cannot read the master password field; `rpId` is validated by both the content script and the background worker against the current page domain; content scripts can call whitelisted methods only; TOTP codes are returned to the page only after an explicit user click.
- The Credential Provider only exposes a tile in Credential UI and never touches the Windows sign-in/lock-screen flow.

**Not included in this version**
- Native Windows sign-in/lock-screen Credential Provider tiles, Windows Hello/HPKE unlock, system Passkey Providers (Windows WebAuthn plugin API, macOS AuthenticationServices, Android Credential Manager).
- A macOS system-level Credential Provider (macOS has no third-party provider interface comparable to Windows CredUI); macOS browser autofill uses the Chromium-based browser extension + native host only.
- Mobile apps, end-to-end sync/cloud backup, CSV / 1Password / Bitwarden bulk import.
- Live camera QR scanning (desktop decodes QR images or clipboard screenshots).
- Login form filling inside iframes, WebAuthn takeover in cross-origin iframes, a Firefox extension, passive passkey autofill with `mediation: "conditional"`.
- Protection against local malware, keyloggers, memory dumps, or attacks on an already-unlocked session.

**Implementation notes**
- Memory zeroing is best-effort: Rust strings and egui widget buffers may create temporary copies; only derived keys, master passwords and password fields use `Zeroizing` for deterministic wiping.
- The vault envelope stores KDF parameters/salt/nonce as plaintext JSON; all sensitive data is inside the ciphertext.
- Extension host permissions are `http://*/*` and `https://*/*`; `page.js` (MAIN world), `bridge.js` and `content.js` (ISOLATED world) run only on top-level http/https pages. If you modify/repack the extension, re-run the installer or ensure the native host manifest's `allowed_origins` matches the new extension ID.
- The Windows Provider COM class is `{7C4AE8F2-5C1B-4D9A-A2F6-3D8E1B5C6A70}`; changing the CLSID requires updating `packaging/windows/*credential-provider.ps1`.
- The macOS native host is installed at `~/Library/Application Support/Keyseal/bin/keyseal-native-host`; the extension ID is computed from the `key` in `browser-extension/manifest.json` (`packaging/macos/install-native-host.sh` computes and checks it). Re-run the installer after changing the extension `key`.

## Project layout

```
keyseal/
├── Cargo.toml                            # Cargo workspace
├── .github/workflows/
│   ├── release-stable.yml                # Tag vX.Y.Z → GitHub Release (stable)
│   └── release-prerelease.yml            # Tag containing alpha/beta → GitHub Pre-release
├── assets/
│   ├── demo/totp-demo.png                # Public test QR code (do not use for real accounts)
│   ├── fonts/Geist-Medium.ttf + Geist-Bold.ttf + LXGWWenKai-Medium.ttf + JetBrainsMono-Medium.ttf + OFL-*.txt
│   └── icons/                            # App and .keyseal file icons (ico / png / svg)
├── crates/
│   ├── keyseal-core/                     # UI-agnostic core library (reusable by mobile clients)
│   │   ├── src/crypto.rs                 # Argon2id + XChaCha20-Poly1305 envelope
│   │   ├── src/vault.rs                  # VaultSession create/unlock/save/change password/backup
│   │   ├── src/model.rs                  # Vault / Item / LoginData etc.
│   │   ├── src/totp.rs                   # RFC 6238, otpauth URI, recovery codes
│   │   ├── src/qr.rs                     # QR generation and decoding
│   │   ├── src/passkey.rs                # ES256 passkeys, COSE/SPKI, attestation, assertion signing, import/export
│   │   ├── src/generator.rs              # Strong password generator
│   │   └── src/storage.rs                # Cross-platform data directory (Keyseal)
│   ├── keyseal-desktop/                  # egui / eframe desktop client (i18n, update check, custom title bar)
│   ├── keyseal-native-host/              # Chrome/Edge native messaging host (find/get/totp/passkey_*)
│   ├── keyseal-win-provider/             # Windows Credential Provider COM DLL (CredUI)
│   └── keyseal-cred-demo/                # Credential UI acceptance helper
├── browser-extension/                    # Manifest V3 extension (Chrome / Edge / Brave / Chromium)
│   ├── i18n.js                           # zh/en strings (follows browser language)
│   ├── _locales/                         # Extension name/description locales
│   ├── page.js                           # Page main world: intercept WebAuthn create/get
│   ├── bridge.js                         # Isolated world: Keyseal dialog, unlock/select/confirm, native host calls
│   ├── content.js                        # Isolated world: password/OTP fill and TOTP chip
│   ├── background.js                     # Service worker: native messaging port and method whitelist
│   └── popup.*                           # Extension popup: unlock, search, live TOTP, fill/code buttons
├── packaging/windows/                    # native host and Credential Provider install/uninstall scripts
├── packaging/macos/                      # macOS native host install/uninstall scripts (Chrome / Edge / Chromium / Brave) and local acceptance page
├── docs/screenshots/
├── README.md                             # English README (entry point)
└── README.zh-CN.md                       # Chinese README
```

## Third-party components

- [eframe / egui](https://github.com/emilk/egui) (MIT / Apache-2.0)
- The browser extension has no third-party runtime dependencies; it only uses Chrome Manifest V3 APIs (`nativeMessaging`, `scripting`, `tabs`).
- Argon2, XChaCha20-Poly1305, p256, rqrr, qrcode, url and other Rust ecosystem crates
- The `windows` crate (Windows API / COM bindings)
- Bundled fonts **Geist** (Latin UI), **LXGW WenKai** (Chinese) and **JetBrains Mono** (code), SIL Open Font License 1.1; see `assets/fonts/OFL-*.txt`

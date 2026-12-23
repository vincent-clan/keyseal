//! Credential UI test host for the Keyseal Windows Credential Provider.
//!
//! Install the provider first (administrator PowerShell):
//!   packaging\windows\install-credential-provider.ps1
//! Then run this program, choose the Keyseal tile, unlock the vault, select a
//! login and confirm. The unpacked user name and password are printed so the
//! integration can be verified end to end.

#[cfg(windows)]
fn main() {
    if let Err(err) = run() {
        eprintln!("Keyseal 凭据提供程序测试失败：{err}");
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("该测试程序仅支持 Windows。");
    std::process::exit(1);
}

#[cfg(windows)]
fn run() -> Result<(), String> {
    use windows::core::{BOOL, PCWSTR, PWSTR};
    use windows::Win32::Security::Credentials::{
        CredUIPromptForWindowsCredentialsW, CredUnPackAuthenticationBufferW,
        CREDUIWIN_ENUMERATE_CURRENT_USER, CREDUIWIN_FLAGS, CREDUIWIN_SECURE_PROMPT, CREDUI_INFOW,
        CRED_PACK_FLAGS,
    };
    use windows::Win32::System::Com::CoTaskMemFree;

    fn wide(value: &str) -> Vec<u16> {
        value.encode_utf16().chain(Some(0)).collect()
    }

    let secure = std::env::args().any(|arg| arg == "--secure");
    let message = wide(
        "Keyseal 凭据提供程序测试。\n\
         在 Credential UI 中选择 Keyseal，输入主密码并点击“解锁并读取保险库”，\
         选择登录项后点击“使用凭据”。\n\
         本测试程序会打印返回的用户名和密码，仅用于验证填充链路。",
    );
    let caption = wide("Keyseal 凭据填充测试");
    let info = CREDUI_INFOW {
        cbSize: std::mem::size_of::<CREDUI_INFOW>() as u32,
        hwndParent: windows::Win32::Foundation::HWND::default(),
        pszMessageText: PCWSTR::from_raw(message.as_ptr()),
        pszCaptionText: PCWSTR::from_raw(caption.as_ptr()),
        hbmBanner: windows::Win32::Graphics::Gdi::HBITMAP::default(),
    };

    let mut auth_package = 0u32;
    let mut out_buffer: *mut core::ffi::c_void = std::ptr::null_mut();
    let mut out_size = 0u32;
    let mut save = BOOL(0);
    let mut flags: CREDUIWIN_FLAGS = CREDUIWIN_ENUMERATE_CURRENT_USER;
    if secure {
        flags |= CREDUIWIN_SECURE_PROMPT;
    }

    let result = unsafe {
        CredUIPromptForWindowsCredentialsW(
            Some(&info),
            0,
            &mut auth_package,
            None,
            0,
            &mut out_buffer,
            &mut out_size,
            Some(&mut save),
            flags,
        )
    };
    if result != 0 {
        if result == 1223 {
            println!("已取消凭据提示。");
            return Ok(());
        }
        return Err(format!(
            "CredUIPromptForWindowsCredentialsW 返回错误 {result}（0x{result:08X}）"
        ));
    }
    if out_buffer.is_null() || out_size == 0 {
        return Err("Credential UI 未返回凭据".into());
    }

    let mut user_buf = vec![0u16; 1024];
    let mut domain_buf = vec![0u16; 1024];
    let mut pass_buf = vec![0u16; 1024];
    let mut user_len = user_buf.len() as u32;
    let mut domain_len = domain_buf.len() as u32;
    let mut pass_len = pass_buf.len() as u32;
    let unpack = unsafe {
        CredUnPackAuthenticationBufferW(
            CRED_PACK_FLAGS(0),
            out_buffer,
            out_size,
            Some(PWSTR::from_raw(user_buf.as_mut_ptr())),
            &mut user_len,
            Some(PWSTR::from_raw(domain_buf.as_mut_ptr())),
            Some(&mut domain_len as *mut u32),
            Some(PWSTR::from_raw(pass_buf.as_mut_ptr())),
            &mut pass_len,
        )
    };
    unsafe {
        CoTaskMemFree(Some(out_buffer as *const core::ffi::c_void));
    }
    unpack.map_err(|err| format!("CredUnPackAuthenticationBufferW 失败：{err}"))?;

    let trim = |buf: &[u16], len: u32| -> String {
        let end = (len as usize).min(buf.len());
        String::from_utf16_lossy(
            &buf[..end]
                .iter()
                .copied()
                .take_while(|ch| *ch != 0)
                .collect::<Vec<_>>(),
        )
    };
    let user = trim(&user_buf, user_len);
    let domain = trim(&domain_buf, domain_len);
    let password = trim(&pass_buf, pass_len);

    println!("凭据提供程序返回：");
    println!(
        "  用户名: {}",
        if domain.is_empty() {
            user.clone()
        } else {
            format!("{domain}\\{user}")
        }
    );
    println!("  密码  : {password}");
    println!("  (演示程序明文打印仅用于本地验收，请勿在录屏或共享屏幕上运行)");
    if user.trim().is_empty() || password.is_empty() {
        return Err("返回的用户名或密码为空".into());
    }
    Ok(())
}

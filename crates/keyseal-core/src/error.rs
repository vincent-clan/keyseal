use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{0}")]
    InvalidInput(String),

    #[error("主密码错误，或保险库文件已损坏")]
    InvalidPasswordOrCorrupt,

    #[error("主密码错误")]
    InvalidPassword,

    #[error("保险库已存在：{0}")]
    VaultExists(PathBuf),

    #[error("未找到保险库文件：{0}")]
    VaultNotFound(PathBuf),

    #[error("保险库格式版本不受支持：{0}")]
    UnsupportedFormat(u32),

    #[error("保险库文件损坏：{0}")]
    CorruptVault(String),

    #[error("未识别到二维码")]
    QrNotFound,

    #[error("{0}")]
    InvalidQr(String),

    #[error("二维码内容不是有效的 TOTP 绑定信息：{0}")]
    InvalidOtpauth(String),

    #[error("密钥材料无效：{0}")]
    InvalidKey(String),

    #[error("文件读写失败：{0}")]
    Io(#[from] std::io::Error),

    #[error("数据序列化失败：{0}")]
    Json(#[from] serde_json::Error),
}

pub type Result<T, E = CoreError> = std::result::Result<T, E>;

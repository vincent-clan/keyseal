use std::path::Path;

use image::GrayImage;

use crate::error::{CoreError, Result};
use crate::totp::TotpConfig;

pub const QUIET_ZONE_MODULES: usize = 4;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QrMatrix {
    pub width: usize,
    /// Row-major modules without the quiet zone. `true` means dark.
    pub modules: Vec<bool>,
    pub quiet_zone: usize,
}

impl QrMatrix {
    /// `x`/`y` include the quiet zone; out-of-range coordinates are light.
    pub fn is_dark(&self, x: usize, y: usize) -> bool {
        let start = self.quiet_zone;
        let end = start + self.width;
        if x < start || y < start || x >= end || y >= end {
            return false;
        }
        let mx = x - start;
        let my = y - start;
        self.modules[my * self.width + mx]
    }

    pub fn total_width(&self) -> usize {
        self.width + self.quiet_zone * 2
    }

    pub fn to_luma(&self, scale: usize) -> GrayImage {
        let scale = scale.max(1) as u32;
        let total = self.total_width() as u32;
        let mut image = GrayImage::new(total * scale, total * scale);
        for y in 0..total {
            for x in 0..total {
                let pixel = if self.is_dark(x as usize, y as usize) {
                    0
                } else {
                    255
                };
                for dy in 0..scale {
                    for dx in 0..scale {
                        image.put_pixel(x * scale + dx, y * scale + dy, image::Luma([pixel]));
                    }
                }
            }
        }
        image
    }
}

pub fn encode_qr(text: &str) -> Result<QrMatrix> {
    let code = qrcode::QrCode::new(text.as_bytes())
        .map_err(|err| CoreError::InvalidInput(format!("生成二维码失败：{err}")))?;
    let width = code.width();
    let modules = code
        .to_colors()
        .into_iter()
        .map(|color| color == qrcode::Color::Dark)
        .collect::<Vec<_>>();
    debug_assert_eq!(modules.len(), width * width);
    Ok(QrMatrix {
        width,
        modules,
        quiet_zone: QUIET_ZONE_MODULES,
    })
}

pub fn decode_qr_image(path: &Path) -> Result<String> {
    let image =
        image::open(path).map_err(|err| CoreError::InvalidInput(format!("无法读取图片：{err}")))?;
    decode_qr_gray(&image.to_luma8())
}

pub fn decode_qr_gray(image: &GrayImage) -> Result<String> {
    let width = image.width() as usize;
    let height = image.height() as usize;
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput("图片为空".into()));
    }
    let raw = image.as_raw();
    let mut prepared =
        rqrr::PreparedImage::prepare_from_greyscale(width, height, |x, y| raw[y * width + x]);
    let grids = prepared.detect_grids();
    if grids.is_empty() {
        return Err(CoreError::QrNotFound);
    }
    let mut last_error = None;
    for grid in grids {
        match grid.decode() {
            Ok((_meta, content)) => return Ok(content),
            Err(err) => last_error = Some(err),
        }
    }
    Err(CoreError::InvalidQr(format!(
        "二维码解码失败：{}",
        last_error
            .map(|err| err.to_string())
            .unwrap_or_else(|| "未知错误".into())
    )))
}

/// Decodes RGBA pixels, e.g. from the system clipboard or a camera frame.
pub fn decode_qr_rgba(width: usize, height: usize, rgba: &[u8]) -> Result<String> {
    if width == 0 || height == 0 {
        return Err(CoreError::InvalidInput("图片为空".into()));
    }
    if rgba.len() < width.saturating_mul(height).saturating_mul(4) {
        return Err(CoreError::InvalidInput("图片像素数据不完整".into()));
    }
    let mut gray = GrayImage::new(width as u32, height as u32);
    for y in 0..height {
        for x in 0..width {
            let i = (y * width + x) * 4;
            let r = f32::from(rgba[i]);
            let g = f32::from(rgba[i + 1]);
            let b = f32::from(rgba[i + 2]);
            let luminance = (0.299 * r + 0.587 * g + 0.114 * b)
                .round()
                .clamp(0.0, 255.0) as u8;
            gray.put_pixel(x as u32, y as u32, image::Luma([luminance]));
        }
    }
    decode_qr_gray(&gray)
}

pub fn totp_from_qr_image(path: &Path) -> Result<TotpConfig> {
    let content = decode_qr_image(path)?;
    TotpConfig::from_otpauth_uri(&content)
}

pub fn totp_from_qr_rgba(width: usize, height: usize, rgba: &[u8]) -> Result<TotpConfig> {
    let content = decode_qr_rgba(width, height, rgba)?;
    TotpConfig::from_otpauth_uri(&content)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn qr_roundtrip_through_gray_image() {
        let uri = "otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example";
        let matrix = encode_qr(uri).unwrap();
        let image = matrix.to_luma(4);
        assert_eq!(decode_qr_gray(&image).unwrap(), uri);
    }

    #[test]
    fn qr_roundtrip_through_rgba_pixels() {
        let uri =
            "otpauth://totp/ACME:alice?secret=JBSWY3DPEHPK3PXP&issuer=ACME&digits=6&period=30";
        let matrix = encode_qr(uri).unwrap();
        let gray = matrix.to_luma(4);
        let mut rgba = Vec::with_capacity((gray.width() * gray.height() * 4) as usize);
        for pixel in gray.pixels() {
            rgba.extend_from_slice(&[pixel[0], pixel[0], pixel[0], 255]);
        }
        let config =
            totp_from_qr_rgba(gray.width() as usize, gray.height() as usize, &rgba).unwrap();
        assert_eq!(config.issuer, "ACME");
        assert_eq!(config.account, "alice");
    }

    #[test]
    fn non_qr_image_is_rejected() {
        let blank = GrayImage::from_pixel(64, 64, image::Luma([255]));
        assert!(matches!(decode_qr_gray(&blank), Err(CoreError::QrNotFound)));
    }
}

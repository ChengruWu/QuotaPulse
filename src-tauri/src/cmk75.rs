use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use chrono::{DateTime, Datelike, Local, TimeZone, Timelike, Utc};

use crate::{
    models::{ProviderSnapshot, UsageWindow, WidgetPreferences},
    tray_status::{clamp_percent, resolve_tray_provider, snapshot_can_show_percent, TrayBrand},
};

pub const SCREEN_WIDTH: usize = 240;
pub const SCREEN_HEIGHT: usize = 135;
pub const RGB565_BYTE_LEN: usize = SCREEN_WIDTH * SCREEN_HEIGHT * 2;
pub const CHUNK_PAYLOAD_BYTES: usize = 56;
#[cfg(any(test, target_os = "windows"))]
pub const TOTAL_PACKETS: usize = RGB565_BYTE_LEN.div_ceil(CHUNK_PAYLOAD_BYTES);

const CMK75_VENDOR_ID: u16 = 0x3151;
const CMK75_PRODUCT_ID: u16 = 0x4015;
const CMK75_USAGE_PAGE: u16 = 0xFFFF;
const CMK75_USAGE: u16 = 0x0002;
const CMK75_EXPECTED_DEVICE_ID: u32 = 3411;

const CMD_GET_LED_PARAM: u8 = 0x87;
const CMD_GET_DEVICE_ID: u8 = 0x8F;
const CMD_GET_TFT_LCD_DATA: u8 = 0xA5;
const CMD_SET_TFT_LCD_DATA: u8 = 0x25;

const PACKET_DELAY_MS: u64 = 3;
const FAILURE_RETRY_COOLDOWN: Duration = Duration::from_secs(60);
const LOW_FREQ_PERCENT_STEP: u8 = 5;
const LOW_FREQ_REFRESH_INTERVAL: Duration = Duration::from_secs(30 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CardTier {
    Healthy,
    Caution,
    Critical,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmk75CoreSignature {
    pub layer: u8,
    pub brand: TrayBrand,
    pub brand_badge: String,
    pub percent: Option<u8>,
    pub tier: CardTier,
    pub status_badge: String,
    pub secondary_line: String,
    pub language: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cmk75CardModel {
    pub low_frequency: bool,
    pub core: Cmk75CoreSignature,
    pub reset_title: String,
    pub reset_value: String,
    pub remaining_minutes: Option<i64>,
}

pub fn format_reset_clock_in_tz<Tz: TimeZone>(
    resets_at: Option<&str>,
    now: DateTime<Tz>,
    language: &str,
) -> (Option<i64>, String) {
    let Some(target) = resets_at.and_then(|value| DateTime::parse_from_rfc3339(value).ok()) else {
        return (None, "--".into());
    };
    let now_utc = now.with_timezone(&Utc);
    let target_utc = target.with_timezone(&Utc);
    let delta_secs = target_utc.signed_duration_since(now_utc).num_seconds();
    if delta_secs <= 0 {
        let label = if language == "en" {
            "Soon"
        } else {
            "即将重置"
        };
        return (Some(0), label.into());
    }
    let remaining_minutes = (delta_secs + 59) / 60;
    let tz = now.timezone();
    let target_local = target_utc.with_timezone(&tz);
    let day_diff = target_local
        .date_naive()
        .signed_duration_since(now.date_naive())
        .num_days();
    let formatted = if day_diff == 0 {
        format!("{:02}:{:02}", target_local.hour(), target_local.minute())
    } else if day_diff == 1 {
        if language == "en" {
            format!("Tmr {:02}:{:02}", target_local.hour(), target_local.minute())
        } else {
            format!("明 {:02}:{:02}", target_local.hour(), target_local.minute())
        }
    } else {
        format!(
            "{}/{} {:02}:{:02}",
            target_local.month(),
            target_local.day(),
            target_local.hour(),
            target_local.minute()
        )
    };
    (Some(remaining_minutes), formatted)
}

pub fn countdown_cooldown_for(remaining_minutes: Option<i64>) -> Duration {
    match remaining_minutes {
        Some(m) if m <= 10 => Duration::from_secs(60),
        Some(m) if m < 60 => Duration::from_secs(120),
        _ => Duration::from_secs(300),
    }
}

struct SelectedCardSource<'a> {
    brand: TrayBrand,
    badge: &'static str,
    login_app: &'static str,
    snapshot: Option<&'a ProviderSnapshot>,
    primary: Option<&'a UsageWindow>,
    secondary_label_zh: &'static str,
    secondary_label_en: &'static str,
    secondary: Option<&'a UsageWindow>,
}

fn select_card_source<'a>(
    snapshots: &'a [ProviderSnapshot],
    resolved_provider: &str,
) -> SelectedCardSource<'a> {
    let codex = snapshots.iter().find(|item| item.provider == "codex");
    let gemini = snapshots.iter().find(|item| item.provider == "gemini");
    match resolved_provider {
        "codex_weekly" => SelectedCardSource {
            brand: TrayBrand::Codex,
            badge: "CODEX · WK",
            login_app: "Codex",
            snapshot: codex,
            primary: codex.and_then(|item| item.weekly_window.as_ref()),
            secondary_label_zh: "5h额度",
            secondary_label_en: "5H",
            secondary: codex.and_then(|item| item.short_window.as_ref()),
        },
        "gemini" => SelectedCardSource {
            brand: TrayBrand::Gemini,
            badge: "GEMINI · 5H",
            login_app: "Antigravity",
            snapshot: gemini,
            primary: gemini.and_then(|item| item.short_window.as_ref()),
            secondary_label_zh: "周额度",
            secondary_label_en: "WK",
            secondary: gemini.and_then(|item| item.weekly_window.as_ref()),
        },
        "gemini_weekly" => SelectedCardSource {
            brand: TrayBrand::Gemini,
            badge: "GEMINI · WK",
            login_app: "Antigravity",
            snapshot: gemini,
            primary: gemini.and_then(|item| item.weekly_window.as_ref()),
            secondary_label_zh: "5h额度",
            secondary_label_en: "5H",
            secondary: gemini.and_then(|item| item.short_window.as_ref()),
        },
        "antigravity_3p" => {
            let pool = gemini.and_then(|item| {
                item.extra_pools
                    .iter()
                    .find(|pool| pool.id == "antigravity_3p")
            });
            SelectedCardSource {
                brand: TrayBrand::Antigravity3p,
                badge: "CLAUDE/GPT · 5H",
                login_app: "Antigravity",
                snapshot: gemini,
                primary: pool.and_then(|item| item.short_window.as_ref()),
                secondary_label_zh: "周额度",
                secondary_label_en: "WK",
                secondary: pool.and_then(|item| item.weekly_window.as_ref()),
            }
        }
        "antigravity_3p_weekly" => {
            let pool = gemini.and_then(|item| {
                item.extra_pools
                    .iter()
                    .find(|pool| pool.id == "antigravity_3p")
            });
            SelectedCardSource {
                brand: TrayBrand::Antigravity3p,
                badge: "CLAUDE/GPT · WK",
                login_app: "Antigravity",
                snapshot: gemini,
                primary: pool.and_then(|item| item.weekly_window.as_ref()),
                secondary_label_zh: "5h额度",
                secondary_label_en: "5H",
                secondary: pool.and_then(|item| item.short_window.as_ref()),
            }
        }
        "gemini_argon_weekly" | "gemini_argon" => {
            let pool = gemini.and_then(|item| {
                item.extra_pools
                    .iter()
                    .find(|pool| pool.id == "gemini_argon")
            });
            SelectedCardSource {
                brand: TrayBrand::GeminiArgon,
                badge: "ARGON · WK",
                login_app: "Antigravity",
                snapshot: gemini,
                primary: pool.and_then(|item| item.weekly_window.as_ref()),
                secondary_label_zh: "Gemini",
                secondary_label_en: "Gemini",
                secondary: gemini.and_then(|item| {
                    item.short_window
                        .as_ref()
                        .or(item.weekly_window.as_ref())
                }),
            }
        }
        _ => SelectedCardSource {
            brand: TrayBrand::Codex,
            badge: "CODEX · 5H",
            login_app: "Codex",
            snapshot: codex,
            primary: codex.and_then(|item| item.short_window.as_ref()),
            secondary_label_zh: "周额度",
            secondary_label_en: "WK",
            secondary: codex.and_then(|item| item.weekly_window.as_ref()),
        },
    }
}

pub fn build_card_model(
    snapshots: &[ProviderSnapshot],
    preferences: &WidgetPreferences,
    now: DateTime<Utc>,
) -> Cmk75CardModel {
    build_card_model_in_tz(snapshots, preferences, now.with_timezone(&Local))
}

pub fn build_card_model_in_tz<Tz: TimeZone>(
    snapshots: &[ProviderSnapshot],
    preferences: &WidgetPreferences,
    now: DateTime<Tz>,
) -> Cmk75CardModel {
    let prefs = preferences.clone().normalized();
    let is_en = prefs.language == "en";
    let now_utc = now.with_timezone(&Utc);
    let resolved = resolve_tray_provider(snapshots, &prefs, now_utc, false);
    let selected = select_card_source(snapshots, &resolved);
    let reset_title = if is_en { "RESETS AT" } else { "重置时间" }.to_string();

    let Some(snapshot) = selected.snapshot else {
        return Cmk75CardModel {
            core: Cmk75CoreSignature {
                layer: prefs.cmk75_layer,
                brand: selected.brand,
                brand_badge: selected.badge.into(),
                percent: None,
                tier: CardTier::Unknown,
                status_badge: if is_en { "N/A" } else { "不可用" }.into(),
                secondary_line: if is_en { "Waiting..." } else { "等待刷新" }.into(),
                language: prefs.language,
            },
            low_frequency: prefs.cmk75_sync_mode == "low",
            reset_title,
            reset_value: "--".into(),
            remaining_minutes: None,
        };
    };

    if snapshot.status == "signed_out" {
        return Cmk75CardModel {
            core: Cmk75CoreSignature {
                layer: prefs.cmk75_layer,
                brand: selected.brand,
                brand_badge: selected.badge.into(),
                percent: None,
                tier: CardTier::Unknown,
                status_badge: if is_en { "LOGIN" } else { "未登录" }.into(),
                secondary_line: if is_en {
                    format!("Sign in {}", selected.login_app)
                } else {
                    format!("请登录 {}", selected.login_app)
                },
                language: prefs.language,
            },
            low_frequency: prefs.cmk75_sync_mode == "low",
            reset_title,
            reset_value: "--".into(),
            remaining_minutes: None,
        };
    }

    let can_show = snapshot_can_show_percent(snapshot, now_utc);
    let Some(window) = selected.primary.filter(|_| can_show) else {
        let expired = snapshot.status == "stale";
        let status_badge = match (expired, is_en) {
            (true, true) => "EXPIRED",
            (true, false) => "已过期",
            (false, true) => "N/A",
            (false, false) => "不可用",
        };
        return Cmk75CardModel {
            core: Cmk75CoreSignature {
                layer: prefs.cmk75_layer,
                brand: selected.brand,
                brand_badge: selected.badge.into(),
                percent: None,
                tier: CardTier::Unknown,
                status_badge: status_badge.into(),
                secondary_line: if is_en { "Waiting..." } else { "等待刷新" }.into(),
                language: prefs.language,
            },
            low_frequency: prefs.cmk75_sync_mode == "low",
            reset_title,
            reset_value: "--".into(),
            remaining_minutes: None,
        };
    };

    let percent = clamp_percent(window.remaining_percent);
    let is_stale = snapshot.status == "stale";
    let (tier, status_badge) = if is_stale {
        (CardTier::Unknown, if is_en { "STALE" } else { "已过期" })
    } else if percent >= 50 {
        (CardTier::Healthy, if is_en { "OK" } else { "健康" })
    } else if percent >= 10 {
        (CardTier::Caution, if is_en { "WARN" } else { "预警" })
    } else {
        (CardTier::Critical, if is_en { "LOW" } else { "告急" })
    };

    let (remaining_minutes, reset_value) =
        format_reset_clock_in_tz(window.resets_at.as_deref(), now, &prefs.language);

    let secondary_line = if let Some(sec) = selected.secondary {
        let sec_pct = clamp_percent(sec.remaining_percent);
        let label = if is_en {
            selected.secondary_label_en
        } else {
            selected.secondary_label_zh
        };
        format!("{label} {sec_pct}%")
    } else if let Some(plan) = snapshot.plan.as_deref().filter(|p| !p.trim().is_empty()) {
        if is_en {
            format!("PLAN {plan}")
        } else {
            format!("{plan} 方案")
        }
    } else {
        "QuotaPulse".into()
    };

    Cmk75CardModel {
        core: Cmk75CoreSignature {
            layer: prefs.cmk75_layer,
            brand: selected.brand,
            brand_badge: selected.badge.into(),
            percent: Some(percent),
            tier,
            status_badge: status_badge.into(),
            secondary_line,
            language: prefs.language,
        },
        low_frequency: prefs.cmk75_sync_mode == "low",
        reset_title,
        reset_value,
        remaining_minutes,
    }
}

struct Palette {
    primary: [u8; 3],
    bright: [u8; 3],
    glow: [u8; 3],
}

fn tier_palette(tier: CardTier) -> Palette {
    match tier {
        CardTier::Healthy => Palette {
            primary: [0x39, 0x7A, 0xE0],
            bright: [0x38, 0xBD, 0xF8],
            glow: [0x16, 0x35, 0x62],
        },
        CardTier::Caution => Palette {
            primary: [0xD9, 0x9A, 0x2B],
            bright: [0xFB, 0xBF, 0x24],
            glow: [0x4E, 0x35, 0x10],
        },
        CardTier::Critical => Palette {
            primary: [0xE8, 0x5B, 0x4A],
            bright: [0xFB, 0x71, 0x85],
            glow: [0x55, 0x1D, 0x1D],
        },
        CardTier::Unknown => Palette {
            primary: [0x6B, 0x72, 0x80],
            bright: [0x94, 0xA3, 0xB8],
            glow: [0x24, 0x2D, 0x3F],
        },
    }
}

fn brand_accent(brand: TrayBrand) -> [u8; 3] {
    match brand {
        TrayBrand::Codex => [0xFF, 0x7D, 0x62],
        TrayBrand::Gemini => [0x4B, 0x7B, 0xF5],
        TrayBrand::Antigravity3p => [0xA7, 0x8B, 0xFA],
        TrayBrand::GeminiArgon => [0x26, 0xB5, 0xC8],
    }
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    let t = t.clamp(0.0, 1.0);
    (a as f32 + (b as f32 - a as f32) * t).round().clamp(0.0, 255.0) as u8
}

fn blend_pixel(buf: &mut [u8], x: usize, y: usize, rgb: [u8; 3], alpha: f32) {
    if x >= SCREEN_WIDTH || y >= SCREEN_HEIGHT || alpha <= 0.001 {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let idx = (y * SCREEN_WIDTH + x) * 4;
    let inv = 1.0 - a;
    buf[idx] = (buf[idx] as f32 * inv + rgb[0] as f32 * a).round() as u8;
    buf[idx + 1] = (buf[idx + 1] as f32 * inv + rgb[1] as f32 * a).round() as u8;
    buf[idx + 2] = (buf[idx + 2] as f32 * inv + rgb[2] as f32 * a).round() as u8;
    buf[idx + 3] = 0xFF;
}

fn sd_rounded_box(px: f32, py: f32, x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let hw = w * 0.5;
    let hh = h * 0.5;
    let cx = x + hw;
    let cy = y + hh;
    let radius = r.min(hw).min(hh);
    let qx = (px - cx).abs() - (hw - radius);
    let qy = (py - cy).abs() - (hh - radius);
    let out_x = qx.max(0.0);
    let out_y = qy.max(0.0);
    (out_x * out_x + out_y * out_y).sqrt() + qx.max(qy).min(0.0) - radius
}

fn fill_rounded_rect(buf: &mut [u8], x: f32, y: f32, w: f32, h: f32, r: f32, rgb: [u8; 3], alpha: f32) {
    let x0 = (x - 1.5).floor().max(0.0) as usize;
    let y0 = (y - 1.5).floor().max(0.0) as usize;
    let x1 = (x + w + 1.5).ceil().min(SCREEN_WIDTH as f32) as usize;
    let y1 = (y + h + 1.5).ceil().min(SCREEN_HEIGHT as f32) as usize;
    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let d = sd_rounded_box(fx, fy, x, y, w, h, r);
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(buf, px, py, rgb, cov * alpha);
            }
        }
    }
}

fn stroke_rounded_rect(
    buf: &mut [u8],
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: f32,
    stroke_width: f32,
    rgb: [u8; 3],
    alpha: f32,
) {
    let half_w = stroke_width * 0.5;
    let pad = half_w + 2.0;
    let x0 = (x - pad).floor().max(0.0) as usize;
    let y0 = (y - pad).floor().max(0.0) as usize;
    let x1 = (x + w + pad).ceil().min(SCREEN_WIDTH as f32) as usize;
    let y1 = (y + h + pad).ceil().min(SCREEN_HEIGHT as f32) as usize;
    for py in y0..y1 {
        let fy = py as f32 + 0.5;
        for px in x0..x1 {
            let fx = px as f32 + 0.5;
            let d = sd_rounded_box(fx, fy, x, y, w, h, r).abs();
            let cov = (half_w + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(buf, px, py, rgb, cov * alpha);
            }
        }
    }
}

fn fill_circle(buf: &mut [u8], cx: f32, cy: f32, radius: f32, rgb: [u8; 3], alpha: f32) {
    let x0 = (cx - radius - 1.5).floor().max(0.0) as usize;
    let y0 = (cy - radius - 1.5).floor().max(0.0) as usize;
    let x1 = (cx + radius + 1.5).ceil().min(SCREEN_WIDTH as f32) as usize;
    let y1 = (cy + radius + 1.5).ceil().min(SCREEN_HEIGHT as f32) as usize;
    for py in y0..y1 {
        let dy = py as f32 + 0.5 - cy;
        for px in x0..x1 {
            let dx = px as f32 + 0.5 - cx;
            let d = (dx * dx + dy * dy).sqrt() - radius;
            let cov = (0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                blend_pixel(buf, px, py, rgb, cov * alpha);
            }
        }
    }
}

fn draw_vline(buf: &mut [u8], x: usize, y0: usize, y1: usize, rgb: [u8; 3], alpha: f32) {
    if x >= SCREEN_WIDTH {
        return;
    }
    for y in y0.min(SCREEN_HEIGHT)..y1.min(SCREEN_HEIGHT) {
        blend_pixel(buf, x, y, rgb, alpha);
    }
}

fn fill_progress_bar(buf: &mut [u8], percent: u8, palette: &Palette) {
    let x = 12.0f32;
    let y = 108.0f32;
    let w = (SCREEN_WIDTH as f32) - 24.0;
    let h = 15.0f32;
    let r = 7.5f32;

    fill_rounded_rect(buf, x, y, w, h, r, [0x18, 0x23, 0x38], 1.0);

    if percent > 0 {
        let fill_w = (w * (percent as f32 / 100.0)).max(14.0).min(w);
        let x0 = x.floor() as usize;
        let y0 = y.floor() as usize;
        let x1 = (x + fill_w + 1.5).ceil().min(SCREEN_WIDTH as f32) as usize;
        let y1 = (y + h + 1.5).ceil().min(SCREEN_HEIGHT as f32) as usize;
        for py in y0..y1 {
            let fy = py as f32 + 0.5;
            for px in x0..x1 {
                let fx = px as f32 + 0.5;
                let track_cov = (0.5 - sd_rounded_box(fx, fy, x, y, w, h, r)).clamp(0.0, 1.0);
                if track_cov <= 0.0 {
                    continue;
                }
                let fill_cov = (0.5 - sd_rounded_box(fx, fy, x, y, fill_w, h, r)).clamp(0.0, 1.0);
                let cov = track_cov.min(fill_cov);
                if cov > 0.0 {
                    let t = ((fx - x) / w).clamp(0.0, 1.0);
                    let rgb = [
                        lerp_u8(palette.primary[0], palette.bright[0], t),
                        lerp_u8(palette.primary[1], palette.bright[1], t),
                        lerp_u8(palette.primary[2], palette.bright[2], t),
                    ];
                    blend_pixel(buf, px, py, rgb, cov);
                }
            }
        }
    }

    for q in 1..=3 {
        let tx = (x + w * (q as f32 / 4.0)).round() as usize;
        draw_vline(buf, tx, (y + 2.0) as usize, (y + h - 2.0) as usize, [0x0A, 0x0F, 0x1C], 0.28);
    }

    stroke_rounded_rect(buf, x, y, w, h, r, 1.0, [0x64, 0x74, 0x8B], 0.30);
}

pub fn render_card_rgba(model: &Cmk75CardModel) -> Vec<u8> {
    let mut buf = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
    let palette = tier_palette(model.core.tier);
    let brand_color = brand_accent(model.core.brand);
    let is_en = model.core.language == "en";
    let ui_font = if is_en { "Segoe UI" } else { "Microsoft YaHei UI" };

    // 1. Deep dark gradient background (strictly non-zero RGB everywhere) + soft aurora glow
    let bg_start = [0x0Au8, 0x0F, 0x1C];
    let bg_end = [0x0Eu8, 0x17, 0x2A];
    let glow_cx = 65.0f32;
    let glow_cy = 47.5f32;
    let glow_rx = 95.0f32;
    let glow_ry = 72.5f32;

    for y in 0..SCREEN_HEIGHT {
        let fy = y as f32 + 0.5;
        let dy = (fy - glow_cy) / glow_ry;
        for x in 0..SCREEN_WIDTH {
            let fx = x as f32 + 0.5;
            let t = ((fx * 0.82 + fy * 0.57) / (SCREEN_WIDTH as f32 * 0.82 + SCREEN_HEIGHT as f32 * 0.57))
                .clamp(0.0, 1.0);
            let idx = (y * SCREEN_WIDTH + x) * 4;
            buf[idx] = lerp_u8(bg_start[0], bg_end[0], t);
            buf[idx + 1] = lerp_u8(bg_start[1], bg_end[1], t);
            buf[idx + 2] = lerp_u8(bg_start[2], bg_end[2], t);
            buf[idx + 3] = 0xFF;

            let dx = (fx - glow_cx) / glow_rx;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist < 1.0 {
                let falloff = (1.0 - dist) * (1.0 - dist);
                blend_pixel(&mut buf, x, y, palette.glow, falloff * 0.42);
            }
        }
    }

    // Subtle outer frame border
    stroke_rounded_rect(
        &mut buf,
        1.5,
        1.5,
        SCREEN_WIDTH as f32 - 3.0,
        SCREEN_HEIGHT as f32 - 3.0,
        10.0,
        1.4,
        palette.primary,
        0.38,
    );

    // 2. Top-left brand pill
    let badge_mask = render_text_mask(&model.core.brand_badge, "Segoe UI", 13, true);
    let pill_w = (badge_mask.ink_width() as f32 + 28.0).clamp(64.0, 158.0);
    fill_rounded_rect(&mut buf, 10.0, 9.0, pill_w, 22.0, 11.0, [0x16, 0x22, 0x38], 0.75);
    stroke_rounded_rect(&mut buf, 10.0, 9.0, pill_w, 22.0, 11.0, 1.0, brand_color, 0.52);
    fill_circle(&mut buf, 20.5, 20.0, 3.5, brand_color, 1.0);
    blit_text_centered_y(&mut buf, &badge_mask, 28, 9, 22, [0xE8, 0xF0, 0xFE], (10.0 + pill_w - 6.0) as usize);

    // Top-right health status pill
    let status_mask = render_text_mask(&model.core.status_badge, ui_font, 12, true);
    let status_w = status_mask.ink_width().max(20) as f32;
    let st_w = (status_w + 16.0).clamp(44.0, 68.0);
    let st_x = SCREEN_WIDTH as f32 - 10.0 - st_w;
    fill_rounded_rect(&mut buf, st_x, 9.0, st_w, 22.0, 11.0, palette.primary, 0.26);
    stroke_rounded_rect(&mut buf, st_x, 9.0, st_w, 22.0, 11.0, 1.0, palette.bright, 0.72);
    blit_text_centered(&mut buf, &status_mask, st_x.round() as i32, 9, st_w.round() as i32, 22, palette.bright);

    // 3. Center-left hero percentage (pane x = 10..130, y = 36..102)
    if let Some(pct) = model.core.percent {
        let num_str = pct.to_string();
        let num_px = if pct >= 100 { 47 } else { 56 };
        let num_mask = render_text_mask(&num_str, "Segoe UI", num_px, true);
        let pct_mask = render_text_mask("%", "Segoe UI", 24, true);

        let gap = 3i32;
        let total_ink_w = num_mask.ink_width() as i32 + gap + pct_mask.ink_width() as i32;
        let pane_x = 10i32;
        let pane_w = 120i32;
        let start_x = pane_x + ((pane_w - total_ink_w) / 2).max(0);

        let num_ink_h = num_mask.ink_height() as i32;
        let target_ink_top = 37 + ((64 - num_ink_h) / 2).max(0);
        let num_draw_y = target_ink_top - num_mask.ink_top as i32;
        let num_draw_x = start_x - num_mask.ink_left as i32;

        // Baseline align '%' to the hero number
        let baseline_y = num_draw_y + num_mask.ascent;
        let pct_draw_y = baseline_y - pct_mask.ascent;
        let pct_draw_x = start_x + num_mask.ink_width() as i32 + gap - pct_mask.ink_left as i32;

        blit_text_raw(&mut buf, &num_mask, num_draw_x, num_draw_y, [0xF8, 0xFA, 0xFC], 132);
        blit_text_raw(&mut buf, &pct_mask, pct_draw_x, pct_draw_y, palette.bright, 132);
    } else {
        let dash_mask = render_text_mask("--", "Segoe UI", 48, true);
        blit_text_centered(&mut buf, &dash_mask, 10, 38, 120, 62, [0x94, 0xA3, 0xB8]);
    }

    // Vertical divider
    draw_vline(&mut buf, 134, 44, 96, [0x94, 0xA3, 0xB8], 0.26);

    // Right info column (x = 143..230)
    let title_mask = render_text_mask(&model.reset_title, ui_font, 11, false);
    blit_text_ink_origin(&mut buf, &title_mask, 143, 44, [0x94, 0xA3, 0xB8], 230);

    let reset_is_ascii = model.reset_value.is_ascii();
    let reset_font = if reset_is_ascii { "Segoe UI" } else { "Microsoft YaHei UI" };
    let size_candidates: &[i32] = if reset_is_ascii {
        &[20, 18, 16, 15, 14, 13]
    } else {
        &[17, 16, 15, 14, 13]
    };
    let mut val_mask = TextMask::empty();
    for &px in size_candidates {
        val_mask = render_text_mask(&model.reset_value, reset_font, px, true);
        if val_mask.ink_width() <= 86 {
            break;
        }
    }
    blit_text_centered_y(&mut buf, &val_mask, 143, 60, 20, [0xF1, 0xF5, 0xF9], 231);

    let sub_mask = render_text_mask(&model.core.secondary_line, ui_font, 11, false);
    blit_text_ink_origin(&mut buf, &sub_mask, 143, 86, [0x8A, 0x9C, 0xB8], 230);

    // 4. Bottom progress bar
    fill_progress_bar(&mut buf, model.core.percent.unwrap_or(0), &palette);

    buf
}

struct TextMask {
    width: usize,
    height: usize,
    ascent: i32,
    ink_left: usize,
    ink_right: usize,
    ink_top: usize,
    ink_bottom: usize,
    alpha: Vec<u8>,
}

impl TextMask {
    fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            ascent: 0,
            ink_left: 0,
            ink_right: 0,
            ink_top: 0,
            ink_bottom: 0,
            alpha: Vec::new(),
        }
    }

    fn ink_width(&self) -> usize {
        self.ink_right.saturating_sub(self.ink_left)
    }

    fn ink_height(&self) -> usize {
        self.ink_bottom.saturating_sub(self.ink_top)
    }
}

fn blit_text_raw(
    buf: &mut [u8],
    mask: &TextMask,
    dst_x: i32,
    dst_y: i32,
    rgb: [u8; 3],
    clip_right: usize,
) {
    if mask.width == 0 || mask.height == 0 {
        return;
    }
    let max_x = clip_right.min(SCREEN_WIDTH);
    for sy in 0..mask.height {
        let dy = dst_y + sy as i32;
        if dy < 0 || dy >= SCREEN_HEIGHT as i32 {
            continue;
        }
        let row_offset = sy * mask.width;
        for sx in 0..mask.width {
            let cov = mask.alpha[row_offset + sx];
            if cov == 0 {
                continue;
            }
            let dx = dst_x + sx as i32;
            if dx < 0 || dx >= max_x as i32 {
                continue;
            }
            blend_pixel(buf, dx as usize, dy as usize, rgb, cov as f32 / 255.0);
        }
    }
}

fn blit_text_ink_origin(
    buf: &mut [u8],
    mask: &TextMask,
    target_x: i32,
    target_y: i32,
    rgb: [u8; 3],
    clip_right: usize,
) {
    blit_text_raw(
        buf,
        mask,
        target_x - mask.ink_left as i32,
        target_y - mask.ink_top as i32,
        rgb,
        clip_right,
    );
}

fn blit_text_centered_y(
    buf: &mut [u8],
    mask: &TextMask,
    target_x: i32,
    box_y: i32,
    box_h: i32,
    rgb: [u8; 3],
    clip_right: usize,
) {
    let ink_h = mask.ink_height() as i32;
    let dst_y = box_y + (box_h - ink_h) / 2 - mask.ink_top as i32;
    let dst_x = target_x - mask.ink_left as i32;
    blit_text_raw(buf, mask, dst_x, dst_y, rgb, clip_right);
}

fn blit_text_centered(
    buf: &mut [u8],
    mask: &TextMask,
    box_x: i32,
    box_y: i32,
    box_w: i32,
    box_h: i32,
    rgb: [u8; 3],
) {
    let ink_w = mask.ink_width() as i32;
    let ink_h = mask.ink_height() as i32;
    let dst_x = box_x + (box_w - ink_w) / 2 - mask.ink_left as i32;
    let dst_y = box_y + (box_h - ink_h) / 2 - mask.ink_top as i32;
    let clip_right = (box_x + box_w).max(0) as usize;
    blit_text_raw(buf, mask, dst_x, dst_y, rgb, clip_right);
}

#[cfg(target_os = "windows")]
mod gdi_text {
    use std::ffi::c_void;

    use super::TextMask;

    #[repr(C)]
    struct BitmapInfoHeader {
        bi_size: u32,
        bi_width: i32,
        bi_height: i32,
        bi_planes: u16,
        bi_bit_count: u16,
        bi_compression: u32,
        bi_size_image: u32,
        bi_x_pels_per_meter: i32,
        bi_y_pels_per_meter: i32,
        bi_clr_used: u32,
        bi_clr_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        bmi_header: BitmapInfoHeader,
        bmi_colors: [u32; 1],
    }

    #[repr(C)]
    struct Size {
        cx: i32,
        cy: i32,
    }

    #[repr(C)]
    struct TextMetricW {
        tm_height: i32,
        tm_ascent: i32,
        tm_descent: i32,
        tm_internal_leading: i32,
        tm_external_leading: i32,
        tm_ave_char_width: i32,
        tm_max_char_width: i32,
        tm_weight: i32,
        tm_overhang: i32,
        tm_digitized_aspect_x: i32,
        tm_digitized_aspect_y: i32,
        tm_first_char: u16,
        tm_last_char: u16,
        tm_default_char: u16,
        tm_break_char: u16,
        tm_italic: u8,
        tm_underlined: u8,
        tm_struck_out: u8,
        tm_pitch_and_family: u8,
        tm_char_set: u8,
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateCompatibleDC(hdc: *mut c_void) -> *mut c_void;
        fn DeleteDC(hdc: *mut c_void) -> i32;
        fn CreateDIBSection(
            hdc: *mut c_void,
            pbmi: *const BitmapInfo,
            usage: u32,
            ppv_bits: *mut *mut c_void,
            h_section: *mut c_void,
            offset: u32,
        ) -> *mut c_void;
        fn SelectObject(hdc: *mut c_void, h: *mut c_void) -> *mut c_void;
        fn DeleteObject(ho: *mut c_void) -> i32;
        fn CreateFontW(
            c_height: i32,
            c_width: i32,
            c_escapement: i32,
            c_orientation: i32,
            c_weight: i32,
            b_italic: u32,
            b_underline: u32,
            b_strike_out: u32,
            i_char_set: u32,
            i_out_precision: u32,
            i_clip_precision: u32,
            i_quality: u32,
            i_pitch_and_family: u32,
            psz_face_name: *const u16,
        ) -> *mut c_void;
        fn SetBkMode(hdc: *mut c_void, mode: i32) -> i32;
        fn SetTextColor(hdc: *mut c_void, color: u32) -> u32;
        fn GetTextExtentPoint32W(
            hdc: *mut c_void,
            lp_string: *const u16,
            c: i32,
            psizl: *mut Size,
        ) -> i32;
        fn GetTextMetricsW(hdc: *mut c_void, lptm: *mut TextMetricW) -> i32;
        fn ExtTextOutW(
            hdc: *mut c_void,
            x: i32,
            y: i32,
            options: u32,
            lprect: *const c_void,
            lp_string: *const u16,
            c: u32,
            lp_dx: *const i32,
        ) -> i32;
        fn GdiFlush() -> i32;
    }

    pub fn render_text_mask(text: &str, font_face: &str, em_px: i32, bold: bool) -> TextMask {
        if text.is_empty() {
            return TextMask::empty();
        }
        let wide_text: Vec<u16> = text.encode_utf16().collect();
        let wide_font: Vec<u16> = font_face.encode_utf16().chain(std::iter::once(0)).collect();

        unsafe {
            let hdc = CreateCompatibleDC(std::ptr::null_mut());
            if hdc.is_null() {
                return TextMask::empty();
            }

            let hfont = CreateFontW(
                -em_px.max(6),
                0,
                0,
                0,
                if bold { 700 } else { 400 },
                0,
                0,
                0,
                1, // DEFAULT_CHARSET
                4, // OUT_TT_PRECIS
                0, // CLIP_DEFAULT_PRECIS
                4, // ANTIALIASED_QUALITY (grayscale AA, no ClearType RGB fringing)
                0,
                wide_font.as_ptr(),
            );
            if hfont.is_null() {
                DeleteDC(hdc);
                return TextMask::empty();
            }

            let old_font = SelectObject(hdc, hfont);
            let mut extent = Size { cx: 0, cy: 0 };
            let mut tm: TextMetricW = std::mem::zeroed();
            let ok_ext = GetTextExtentPoint32W(
                hdc,
                wide_text.as_ptr(),
                wide_text.len() as i32,
                &mut extent,
            ) != 0;
            let _ = GetTextMetricsW(hdc, &mut tm);

            let pad = 4i32;
            let w = (extent.cx.max(1) + pad * 2 + 8).min(360) as usize;
            let h = (extent.cy.max(em_px).max(1) + pad * 2 + 4).min(140) as usize;
            if !ok_ext || w == 0 || h == 0 {
                SelectObject(hdc, old_font);
                DeleteObject(hfont);
                DeleteDC(hdc);
                return TextMask::empty();
            }

            let bmi = BitmapInfo {
                bmi_header: BitmapInfoHeader {
                    bi_size: std::mem::size_of::<BitmapInfoHeader>() as u32,
                    bi_width: w as i32,
                    bi_height: -(h as i32), // top-down DIB
                    bi_planes: 1,
                    bi_bit_count: 32,
                    bi_compression: 0, // BI_RGB
                    bi_size_image: 0,
                    bi_x_pels_per_meter: 0,
                    bi_y_pels_per_meter: 0,
                    bi_clr_used: 0,
                    bi_clr_important: 0,
                },
                bmi_colors: [0],
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let hbmp = CreateDIBSection(
                hdc,
                &bmi,
                0, // DIB_RGB_COLORS
                &mut bits,
                std::ptr::null_mut(),
                0,
            );
            if hbmp.is_null() || bits.is_null() {
                SelectObject(hdc, old_font);
                DeleteObject(hfont);
                DeleteDC(hdc);
                return TextMask::empty();
            }

            let old_bmp = SelectObject(hdc, hbmp);
            SetBkMode(hdc, 1); // TRANSPARENT
            SetTextColor(hdc, 0x00FF_FFFF);
            ExtTextOutW(
                hdc,
                pad,
                pad,
                0,
                std::ptr::null(),
                wide_text.as_ptr(),
                wide_text.len() as u32,
                std::ptr::null(),
            );
            GdiFlush();

            let raw = std::slice::from_raw_parts(bits as *const u8, w * h * 4);
            let mut alpha = vec![0u8; w * h];
            let mut min_x = w;
            let mut max_x = 0usize;
            let mut min_y = h;
            let mut max_y = 0usize;

            for y in 0..h {
                for x in 0..w {
                    let p = (y * w + x) * 4;
                    let cov = raw[p].max(raw[p + 1]).max(raw[p + 2]);
                    if cov > 0 {
                        alpha[y * w + x] = cov;
                        if x < min_x {
                            min_x = x;
                        }
                        if x + 1 > max_x {
                            max_x = x + 1;
                        }
                        if y < min_y {
                            min_y = y;
                        }
                        if y + 1 > max_y {
                            max_y = y + 1;
                        }
                    }
                }
            }

            SelectObject(hdc, old_bmp);
            SelectObject(hdc, old_font);
            DeleteObject(hbmp);
            DeleteObject(hfont);
            DeleteDC(hdc);

            if min_x >= max_x || min_y >= max_y {
                return TextMask::empty();
            }

            TextMask {
                width: w,
                height: h,
                ascent: pad + tm.tm_ascent,
                ink_left: min_x,
                ink_right: max_x,
                ink_top: min_y,
                ink_bottom: max_y,
                alpha,
            }
        }
    }
}

#[cfg(target_os = "windows")]
fn render_text_mask(text: &str, font_face: &str, em_px: i32, bold: bool) -> TextMask {
    gdi_text::render_text_mask(text, font_face, em_px, bold)
}

#[cfg(not(target_os = "windows"))]
fn render_text_mask(_text: &str, _font_face: &str, _em_px: i32, _bold: bool) -> TextMask {
    TextMask::empty()
}

pub fn encode_rgb565_col_major(rgba: &[u8]) -> Vec<u8> {
    assert_eq!(rgba.len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);
    let mut out = Vec::with_capacity(RGB565_BYTE_LEN);
    for x in 0..SCREEN_WIDTH {
        for y in 0..SCREEN_HEIGHT {
            let idx = (y * SCREEN_WIDTH + x) * 4;
            let r = rgba[idx] as u16;
            let g = rgba[idx + 1] as u16;
            let b = rgba[idx + 2] as u16;
            let rgb565 = ((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3);
            out.push((rgb565 >> 8) as u8);
            out.push((rgb565 & 0xFF) as u8);
        }
    }
    out
}

pub fn apply_bit7_checksum(report: &mut [u8; 65]) {
    let sum: u32 = report[1..=7].iter().map(|&b| b as u32).sum();
    report[8] = 255u8.wrapping_sub((sum & 0xFF) as u8);
}

pub fn build_handshake_report(
    layer_one_based: u8,
    data_len: usize,
    width: usize,
    height: usize,
) -> [u8; 65] {
    let layer_idx = layer_one_based.clamp(1, 5) - 1;
    let mut report = [0u8; 65];
    report[0] = 0; // Report ID
    report[1] = CMD_GET_TFT_LCD_DATA;
    report[2] = layer_idx;
    report[3] = 1; // static image (frameNum = 1)
    report[4] = 0; // frameDelay = 0
    report[5] = (data_len & 0xFF) as u8;
    report[6] = ((data_len >> 8) & 0xFF) as u8;
    report[7] = 0;
    apply_bit7_checksum(&mut report);
    report[9] = 0; // left low
    report[10] = 0; // top low
    report[11] = (width & 0xFF) as u8;
    report[12] = (height & 0xFF) as u8;
    report[13] = 0; // left high
    report[14] = 0; // top high
    report[15] = ((width >> 8) & 0xFF) as u8;
    report[16] = ((height >> 8) & 0xFF) as u8;
    report[17] = ((data_len >> 16) & 0xFF) as u8;
    report[18] = ((data_len >> 24) & 0xFF) as u8;
    report[19] = 0; // gifLayer
    report
}

pub fn build_chunk_report(layer_one_based: u8, packet_index: u16, payload: &[u8]) -> [u8; 65] {
    let layer_idx = layer_one_based.clamp(1, 5) - 1;
    let chunk_len = payload.len().min(CHUNK_PAYLOAD_BYTES);
    let mut report = [0u8; 65];
    report[0] = 0; // Report ID
    report[1] = CMD_SET_TFT_LCD_DATA;
    report[2] = layer_idx;
    report[3] = 1; // frameNum
    report[4] = 0; // frameDelay
    report[5] = (packet_index & 0xFF) as u8;
    report[6] = ((packet_index >> 8) & 0xFF) as u8;
    report[7] = chunk_len as u8;
    apply_bit7_checksum(&mut report);
    report[9..9 + chunk_len].copy_from_slice(&payload[..chunk_len]);
    report
}

#[cfg(target_os = "windows")]
mod win_hid {
    use std::{ffi::c_void, thread, time::Duration};

    use super::{
        apply_bit7_checksum, build_chunk_report, build_handshake_report, CHUNK_PAYLOAD_BYTES,
        CMD_GET_DEVICE_ID, CMD_GET_LED_PARAM, CMD_GET_TFT_LCD_DATA, CMK75_EXPECTED_DEVICE_ID,
        CMK75_PRODUCT_ID, CMK75_USAGE, CMK75_USAGE_PAGE, CMK75_VENDOR_ID, PACKET_DELAY_MS,
        RGB565_BYTE_LEN, SCREEN_HEIGHT, SCREEN_WIDTH, TOTAL_PACKETS,
    };

    const INVALID_HANDLE_VALUE: *mut c_void = -1isize as *mut c_void;
    const DIGCF_PRESENT: u32 = 0x02;
    const DIGCF_DEVICEINTERFACE: u32 = 0x10;
    const GENERIC_READ_WRITE: u32 = 0xC000_0000;
    const FILE_SHARE_READ_WRITE: u32 = 0x03;
    const OPEN_EXISTING: u32 = 3;
    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    #[derive(Default)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    #[repr(C)]
    struct SpDeviceInterfaceData {
        cb_size: u32,
        interface_class_guid: Guid,
        flags: u32,
        reserved: usize,
    }

    #[repr(C)]
    struct HiddAttributes {
        size: u32,
        vendor_id: u16,
        product_id: u16,
        version_number: u16,
    }

    #[repr(C)]
    #[derive(Default)]
    struct HidpCaps {
        usage: u16,
        usage_page: u16,
        input_report_byte_length: u16,
        output_report_byte_length: u16,
        feature_report_byte_length: u16,
        reserved: [u16; 17],
        number_link_collection_nodes: u16,
        number_input_button_caps: u16,
        number_input_value_caps: u16,
        number_input_data_indices: u16,
        number_output_button_caps: u16,
        number_output_value_caps: u16,
        number_output_data_indices: u16,
        number_feature_button_caps: u16,
        number_feature_value_caps: u16,
        number_feature_data_indices: u16,
    }

    #[link(name = "hid")]
    extern "system" {
        fn HidD_GetHidGuid(hid_guid: *mut Guid);
        fn HidD_GetAttributes(handle: *mut c_void, attrs: *mut HiddAttributes) -> u8;
        fn HidD_GetPreparsedData(handle: *mut c_void, preparsed: *mut *mut c_void) -> u8;
        fn HidD_FreePreparsedData(preparsed: *mut c_void) -> u8;
        fn HidP_GetCaps(preparsed: *mut c_void, caps: *mut HidpCaps) -> i32;
        fn HidD_SetFeature(handle: *mut c_void, report: *const u8, len: u32) -> u8;
        fn HidD_GetFeature(handle: *mut c_void, report: *mut u8, len: u32) -> u8;
    }

    #[link(name = "setupapi")]
    extern "system" {
        fn SetupDiGetClassDevsW(
            class_guid: *const Guid,
            enumerator: *const u16,
            hwnd_parent: *mut c_void,
            flags: u32,
        ) -> *mut c_void;
        fn SetupDiEnumDeviceInterfaces(
            dev_info: *mut c_void,
            dev_info_data: *mut c_void,
            interface_class_guid: *const Guid,
            member_index: u32,
            device_interface_data: *mut SpDeviceInterfaceData,
        ) -> i32;
        fn SetupDiGetDeviceInterfaceDetailW(
            dev_info: *mut c_void,
            device_interface_data: *mut SpDeviceInterfaceData,
            detail_data: *mut u8,
            detail_data_size: u32,
            required_size: *mut u32,
            device_info_data: *mut c_void,
        ) -> i32;
        fn SetupDiDestroyDeviceInfoList(dev_info: *mut c_void) -> i32;
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn CreateFileW(
            file_name: *const u16,
            desired_access: u32,
            share_mode: u32,
            security_attrs: *mut c_void,
            creation_disposition: u32,
            flags_and_attrs: u32,
            template_file: *mut c_void,
        ) -> *mut c_void;
        fn CloseHandle(handle: *mut c_void) -> i32;
        fn GetLastError() -> u32;
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> *mut c_void;
        fn Process32FirstW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: *mut c_void, lppe: *mut ProcessEntry32W) -> i32;
    }

    #[link(name = "winmm")]
    extern "system" {
        fn timeBeginPeriod(u_period: u32) -> u32;
        fn timeEndPeriod(u_period: u32) -> u32;
    }

    struct HidHandle(*mut c_void);

    impl Drop for HidHandle {
        fn drop(&mut self) {
            if !self.0.is_null() && self.0 != INVALID_HANDLE_VALUE {
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct HighResTimerGuard(bool);

    impl HighResTimerGuard {
        fn enter() -> Self {
            let ok = unsafe { timeBeginPeriod(1) == 0 };
            Self(ok)
        }
    }

    impl Drop for HighResTimerGuard {
        fn drop(&mut self) {
            if self.0 {
                unsafe {
                    timeEndPeriod(1);
                }
            }
        }
    }

    pub(super) fn find_cmk75_device_path() -> Option<Vec<u16>> {
        unsafe {
            let mut hid_guid = Guid::default();
            HidD_GetHidGuid(&mut hid_guid);
            let dev_info = SetupDiGetClassDevsW(
                &hid_guid,
                std::ptr::null(),
                std::ptr::null_mut(),
                DIGCF_PRESENT | DIGCF_DEVICEINTERFACE,
            );
            if dev_info.is_null() || dev_info == INVALID_HANDLE_VALUE {
                return None;
            }

            let mut found = None;
            let mut index = 0u32;
            loop {
                let mut if_data = SpDeviceInterfaceData {
                    cb_size: std::mem::size_of::<SpDeviceInterfaceData>() as u32,
                    interface_class_guid: Guid::default(),
                    flags: 0,
                    reserved: 0,
                };
                if SetupDiEnumDeviceInterfaces(
                    dev_info,
                    std::ptr::null_mut(),
                    &hid_guid,
                    index,
                    &mut if_data,
                ) == 0
                {
                    break;
                }
                index += 1;

                let mut req_size = 0u32;
                SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &mut if_data,
                    std::ptr::null_mut(),
                    0,
                    &mut req_size,
                    std::ptr::null_mut(),
                );
                if req_size < 8 {
                    continue;
                }

                let mut detail_buf = vec![0u8; req_size as usize];
                let cb_detail: u32 = if std::mem::size_of::<usize>() == 8 { 8 } else { 6 };
                detail_buf[0..4].copy_from_slice(&cb_detail.to_ne_bytes());
                if SetupDiGetDeviceInterfaceDetailW(
                    dev_info,
                    &mut if_data,
                    detail_buf.as_mut_ptr(),
                    req_size,
                    &mut req_size,
                    std::ptr::null_mut(),
                ) == 0
                {
                    continue;
                }

                let path_bytes = &detail_buf[4..];
                let mut wide_path = Vec::with_capacity(path_bytes.len() / 2);
                for chunk in path_bytes.chunks_exact(2) {
                    let unit = u16::from_ne_bytes([chunk[0], chunk[1]]);
                    wide_path.push(unit);
                    if unit == 0 {
                        break;
                    }
                }
                if wide_path.last() != Some(&0) {
                    wide_path.push(0);
                }

                let h = CreateFileW(
                    wide_path.as_ptr(),
                    0,
                    FILE_SHARE_READ_WRITE,
                    std::ptr::null_mut(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                );
                if h.is_null() || h == INVALID_HANDLE_VALUE {
                    continue;
                }
                let handle = HidHandle(h);
                let mut attrs = HiddAttributes {
                    size: std::mem::size_of::<HiddAttributes>() as u32,
                    vendor_id: 0,
                    product_id: 0,
                    version_number: 0,
                };
                if HidD_GetAttributes(handle.0, &mut attrs) == 0 {
                    continue;
                }
                if attrs.vendor_id != CMK75_VENDOR_ID || attrs.product_id != CMK75_PRODUCT_ID {
                    continue;
                }

                let mut preparsed: *mut c_void = std::ptr::null_mut();
                if HidD_GetPreparsedData(handle.0, &mut preparsed) == 0 || preparsed.is_null() {
                    continue;
                }
                let mut caps = HidpCaps::default();
                let _ = HidP_GetCaps(preparsed, &mut caps);
                HidD_FreePreparsedData(preparsed);

                if caps.usage_page == CMK75_USAGE_PAGE
                    && caps.usage == CMK75_USAGE
                    && caps.feature_report_byte_length >= 65
                {
                    found = Some(wide_path);
                    break;
                }
            }

            SetupDiDestroyDeviceInfoList(dev_info);
            found
        }
    }

    pub(super) fn is_rhythm_service_running() -> bool {
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap.is_null() || snap == INVALID_HANDLE_VALUE {
                return false;
            }
            let _guard = HidHandle(snap);
            let mut entry: ProcessEntry32W = std::mem::zeroed();
            entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            if Process32FirstW(snap, &mut entry) == 0 {
                return false;
            }
            loop {
                let len = entry
                    .sz_exe_file
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.sz_exe_file.len());
                let name = String::from_utf16_lossy(&entry.sz_exe_file[..len]);
                if name.eq_ignore_ascii_case("rhythm_service.exe") {
                    return true;
                }
                if Process32NextW(snap, &mut entry) == 0 {
                    break;
                }
            }
            false
        }
    }

    fn probe_feature_cmd(handle: *mut c_void, cmd: u8, attempts: usize) -> Option<[u8; 65]> {
        for _ in 0..attempts {
            let mut req = [0u8; 65];
            req[1] = cmd;
            apply_bit7_checksum(&mut req);
            let ok = unsafe { HidD_SetFeature(handle, req.as_ptr(), 65) != 0 };
            if ok {
                thread::sleep(Duration::from_millis(12));
                let mut resp = [0u8; 65];
                if unsafe { HidD_GetFeature(handle, resp.as_mut_ptr(), 65) != 0 } && resp[1] == cmd
                {
                    return Some(resp);
                }
            }
            thread::sleep(Duration::from_millis(20));
        }
        None
    }

    #[cfg(test)]
    pub(super) fn probe_cmk75_readonly() -> Result<(u32, Option<u8>, bool, bool), String> {
        let path = find_cmk75_device_path()
            .ok_or_else(|| "CMK75 HID interface not connected".to_string())?;
        let (handle, exclusive) = unsafe {
            let h_excl = CreateFileW(
                path.as_ptr(),
                GENERIC_READ_WRITE,
                0,
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            );
            if !h_excl.is_null() && h_excl != INVALID_HANDLE_VALUE {
                (HidHandle(h_excl), true)
            } else {
                let h_shared = CreateFileW(
                    path.as_ptr(),
                    GENERIC_READ_WRITE,
                    FILE_SHARE_READ_WRITE,
                    std::ptr::null_mut(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                );
                if h_shared.is_null() || h_shared == INVALID_HANDLE_VALUE {
                    return Err(format!("CreateFileW failed (Win32 error {})", GetLastError()));
                }
                (HidHandle(h_shared), false)
            }
        };
        let dev_resp = probe_feature_cmd(handle.0, CMD_GET_DEVICE_ID, 6)
            .ok_or_else(|| "0x8F probe returned no response".to_string())?;
        let device_id = u32::from_le_bytes([dev_resp[2], dev_resp[3], dev_resp[4], dev_resp[5]]);
        let led_mode = probe_feature_cmd(handle.0, CMD_GET_LED_PARAM, 4).map(|r| r[2]);
        Ok((device_id, led_mode, exclusive, is_rhythm_service_running()))
    }

    pub fn push_frame_to_cmk75<F>(layer_one_based: u8, render_rgb565: F) -> Result<(), String>
    where
        F: FnOnce() -> Vec<u8>,
    {
        let path = find_cmk75_device_path()
            .ok_or_else(|| "CMK75 HID interface not connected".to_string())?;

        let (handle, exclusive) = unsafe {
            let h_excl = CreateFileW(
                path.as_ptr(),
                GENERIC_READ_WRITE,
                0, // exclusive
                std::ptr::null_mut(),
                OPEN_EXISTING,
                0,
                std::ptr::null_mut(),
            );
            if !h_excl.is_null() && h_excl != INVALID_HANDLE_VALUE {
                (HidHandle(h_excl), true)
            } else {
                let h_shared = CreateFileW(
                    path.as_ptr(),
                    GENERIC_READ_WRITE,
                    FILE_SHARE_READ_WRITE,
                    std::ptr::null_mut(),
                    OPEN_EXISTING,
                    0,
                    std::ptr::null_mut(),
                );
                if h_shared.is_null() || h_shared == INVALID_HANDLE_VALUE {
                    return Err(format!(
                        "cannot open CMK75 HID handle (Win32 error {})",
                        GetLastError()
                    ));
                }
                (HidHandle(h_shared), false)
            }
        };

        // Verify device identity (CMK75 = 3411)
        let dev_resp = probe_feature_cmd(handle.0, CMD_GET_DEVICE_ID, 6)
            .ok_or_else(|| "CMK75 did not respond to 0x8F device ID probe".to_string())?;
        let device_id = u32::from_le_bytes([dev_resp[2], dev_resp[3], dev_resp[4], dev_resp[5]]);
        if device_id != CMK75_EXPECTED_DEVICE_ID {
            return Err(format!(
                "unexpected keyboard DeviceID {device_id} (expected {CMK75_EXPECTED_DEVICE_ID})"
            ));
        }

        // If rhythm_service.exe holds MI_02 concurrently while LED is in music/screen sync,
        // skip upload cleanly to prevent partial/corrupted frame writes.
        if !exclusive && is_rhythm_service_running() {
            let led_mode = probe_feature_cmd(handle.0, CMD_GET_LED_PARAM, 4).map(|r| r[2]);
            if matches!(led_mode, None | Some(20..=22)) {
                return Err(format!(
                    "HID contention detected (rhythm_service active, led_mode={led_mode:?}); skipping CMK75 push"
                ));
            }
        }

        // Only render and encode the 240x135 frame once the keyboard is confirmed ready.
        let rgb565 = render_rgb565();
        if rgb565.len() != RGB565_BYTE_LEN {
            return Err(format!(
                "invalid RGB565 frame size {} (expected {})",
                rgb565.len(),
                RGB565_BYTE_LEN
            ));
        }

        let _timer = HighResTimerGuard::enter();

        // Step 1: 0xA5 handshake
        let hs = build_handshake_report(layer_one_based, rgb565.len(), SCREEN_WIDTH, SCREEN_HEIGHT);
        let mut ready = false;
        for _ in 0..15 {
            thread::sleep(Duration::from_millis(10));
            let sent = unsafe { HidD_SetFeature(handle.0, hs.as_ptr(), 65) != 0 };
            if !sent {
                let err = unsafe { GetLastError() };
                return Err(format!("HidD_SetFeature(0xA5) failed (Win32 error {err})"));
            }
            thread::sleep(Duration::from_millis(100));
            let mut resp = [0u8; 65];
            let got = unsafe { HidD_GetFeature(handle.0, resp.as_mut_ptr(), 65) != 0 };
            if got && resp[1] == CMD_GET_TFT_LCD_DATA && resp[2] == 1 {
                ready = true;
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
        if !ready {
            return Err("CMK75 did not acknowledge 0xA5 screen upload handshake".into());
        }
        thread::sleep(Duration::from_millis(100));

        // Step 2: 0x25 chunked RGB565 upload (1158 packets)
        for p in 0..TOTAL_PACKETS {
            let offset = p * CHUNK_PAYLOAD_BYTES;
            let end = (offset + CHUNK_PAYLOAD_BYTES).min(rgb565.len());
            let pkt = build_chunk_report(layer_one_based, p as u16, &rgb565[offset..end]);

            thread::sleep(Duration::from_millis(PACKET_DELAY_MS));
            let mut ok = unsafe { HidD_SetFeature(handle.0, pkt.as_ptr(), 65) != 0 };
            if !ok {
                thread::sleep(Duration::from_millis(10));
                ok = unsafe { HidD_SetFeature(handle.0, pkt.as_ptr(), 65) != 0 };
            }
            if !ok {
                let err = unsafe { GetLastError() };
                return Err(format!(
                    "HidD_SetFeature(0x25) failed at packet {}/{} (Win32 error {err})",
                    p + 1,
                    TOTAL_PACKETS
                ));
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "windows")]
fn push_frame_hardware<F>(layer_one_based: u8, render_rgb565: F) -> Result<(), String>
where
    F: FnOnce() -> Vec<u8>,
{
    win_hid::push_frame_to_cmk75(layer_one_based, render_rgb565)
}

#[cfg(not(target_os = "windows"))]
fn push_frame_hardware<F>(_layer_one_based: u8, _render_rgb565: F) -> Result<(), String>
where
    F: FnOnce() -> Vec<u8>,
{
    Err("CMK75 HID screen push is only supported on Windows".into())
}

#[derive(Debug, Clone)]
struct PushedRecord {
    core: Cmk75CoreSignature,
    reset_value: String,
    pushed_at: Instant,
}

#[derive(Debug, Clone)]
struct PendingJob {
    model: Cmk75CardModel,
    force: bool,
}

#[derive(Default)]
struct SyncWorkerState {
    in_flight: bool,
    pending: Option<PendingJob>,
    last_pushed: Option<PushedRecord>,
    last_failed_at: Option<Instant>,
}

fn should_push_model(
    last_pushed: Option<&PushedRecord>,
    last_failed_at: Option<Instant>,
    model: &Cmk75CardModel,
    now: Instant,
    force: bool,
) -> bool {
    if force {
        return true;
    }
    if let Some(failed_at) = last_failed_at {
        if now.saturating_duration_since(failed_at) < FAILURE_RETRY_COOLDOWN {
            return false;
        }
    }
    let Some(last) = last_pushed else {
        return true;
    };
    if model.low_frequency {
        return should_push_low_frequency(last, model, now);
    }
    if last.core != model.core {
        return true;
    }
    if last.reset_value != model.reset_value {
        let cooldown = countdown_cooldown_for(model.remaining_minutes);
        return now.saturating_duration_since(last.pushed_at) >= cooldown;
    }
    false
}

/// Low-frequency mode: only push on meaningful changes, otherwise refresh at most every 30 minutes.
fn should_push_low_frequency(last: &PushedRecord, model: &Cmk75CardModel, now: Instant) -> bool {
    let a = &last.core;
    let b = &model.core;
    // Structural changes: layer, source, tier (crossing 50% / 10%), status, language, data availability.
    if a.layer != b.layer
        || a.brand != b.brand
        || a.brand_badge != b.brand_badge
        || a.tier != b.tier
        || a.status_badge != b.status_badge
        || a.language != b.language
        || a.percent.is_some() != b.percent.is_some()
    {
        return true;
    }
    // Percentage moved by at least 5 points (also covers a quota reset back to full).
    if let (Some(old), Some(new)) = (a.percent, b.percent) {
        if old.abs_diff(new) >= LOW_FREQ_PERCENT_STEP {
            return true;
        }
    }
    // Small percentage drifts, reset-time transitions, secondary line: periodic refresh only.
    let changed = a != b || last.reset_value != model.reset_value;
    changed && now.saturating_duration_since(last.pushed_at) >= LOW_FREQ_REFRESH_INTERVAL
}

#[derive(Clone, Default)]
pub struct Cmk75SyncManager {
    state: Arc<Mutex<SyncWorkerState>>,
}

impl Cmk75SyncManager {
    pub fn schedule_sync(&self, model: Cmk75CardModel, enabled: bool, force: bool) {
        if !enabled {
            return;
        }
        let now = Instant::now();
        let initial_job = {
            let mut guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            if guard.in_flight {
                let merged_force = force || guard.pending.as_ref().is_some_and(|job| job.force);
                guard.pending = Some(PendingJob {
                    model,
                    force: merged_force,
                });
                return;
            }
            if !should_push_model(
                guard.last_pushed.as_ref(),
                guard.last_failed_at,
                &model,
                now,
                force,
            ) {
                return;
            }
            guard.in_flight = true;
            PendingJob { model, force }
        };

        let shared = Arc::clone(&self.state);
        if std::thread::Builder::new()
            .name("cmk75-hid-sync".into())
            .spawn(move || {
                let mut current = Some(initial_job);
                while let Some(job) = current {
                    let started = Instant::now();
                    let result = push_frame_hardware(job.model.core.layer, || {
                        let rgba = render_card_rgba(&job.model);
                        encode_rgb565_col_major(&rgba)
                    });

                    let finished = Instant::now();
                    let mut guard = shared.lock().unwrap_or_else(|err| err.into_inner());
                    match result {
                        Ok(()) => {
                            guard.last_failed_at = None;
                            guard.last_pushed = Some(PushedRecord {
                                core: job.model.core.clone(),
                                reset_value: job.model.reset_value.clone(),
                                pushed_at: finished,
                            });
                            let status_line = format!(
                                "{} OK layer={} badge=\"{}\" percent={:?} reset=\"{}\" elapsed={:.2}s\n",
                                Utc::now().to_rfc3339(),
                                job.model.core.layer,
                                job.model.core.brand_badge,
                                job.model.core.percent,
                                job.model.reset_value,
                                started.elapsed().as_secs_f32()
                            );
                            let _ = std::fs::write(
                                std::env::temp_dir().join("quotapulse-cmk75.log"),
                                &status_line,
                            );
                            eprint!("cmk75: {status_line}");
                        }
                        Err(err) => {
                            guard.last_failed_at = Some(finished);
                            let status_line = format!(
                                "{} ERR layer={} err={}\n",
                                Utc::now().to_rfc3339(),
                                job.model.core.layer,
                                err
                            );
                            let _ = std::fs::write(
                                std::env::temp_dir().join("quotapulse-cmk75.log"),
                                &status_line,
                            );
                            eprint!("cmk75: {status_line}");
                        }
                    }

                    current = guard.pending.take().filter(|next| {
                        should_push_model(
                            guard.last_pushed.as_ref(),
                            guard.last_failed_at,
                            &next.model,
                            finished,
                            next.force,
                        )
                    });
                    if current.is_none() {
                        guard.in_flight = false;
                    }
                }
            })
            .is_err()
        {
            let mut guard = self.state.lock().unwrap_or_else(|err| err.into_inner());
            guard.in_flight = false;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::{ProviderSnapshot, QuotaPool, UsageWindow};

    fn ts(value: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(value)
            .unwrap()
            .with_timezone(&Utc)
    }

    fn ts_utc8(value: &str) -> DateTime<chrono::FixedOffset> {
        let tz = chrono::FixedOffset::east_opt(8 * 3600).unwrap();
        ts(value).with_timezone(&tz)
    }

    fn window(percent: f64, resets_at: Option<&str>, window_seconds: u64) -> UsageWindow {
        UsageWindow {
            remaining_percent: percent,
            resets_at: resets_at.map(str::to_string),
            window_seconds,
        }
    }

    fn sample_snapshots() -> Vec<ProviderSnapshot> {
        vec![
            ProviderSnapshot {
                provider: "codex".into(),
                display_name: "CODEX".into(),
                plan: Some("PLUS".into()),
                short_window: Some(window(74.0, Some("2026-12-20T14:25:00Z"), 18_000)),
                weekly_window: Some(window(42.0, Some("2026-12-24T12:00:00Z"), 604_800)),
                extra_pools: Vec::new(),
                reset_credits: None,
                reset_credit_expires_at: Vec::new(),
                updated_at: "2026-12-20T12:00:00Z".into(),
                status: "ok".into(),
                message: None,
            },
            ProviderSnapshot {
                provider: "gemini".into(),
                display_name: "GEMINI".into(),
                plan: Some("PRO".into()),
                short_window: Some(window(43.4, Some("2026-12-20T17:15:00Z"), 18_000)),
                weekly_window: Some(window(88.0, Some("2026-12-26T00:00:00Z"), 604_800)),
                extra_pools: vec![
                    QuotaPool {
                        id: "antigravity_3p".into(),
                        display_name: "Claude & GPT".into(),
                        short_window: Some(window(7.0, Some("2026-12-20T12:24:00Z"), 18_000)),
                        weekly_window: Some(window(55.0, Some("2026-12-25T00:00:00Z"), 604_800)),
                    },
                    QuotaPool {
                        id: "gemini_argon".into(),
                        display_name: "Gemini 4 Argon".into(),
                        short_window: None,
                        weekly_window: Some(window(100.0, Some("2026-12-27T00:00:00Z"), 604_800)),
                    },
                ],
                reset_credits: None,
                reset_credit_expires_at: Vec::new(),
                updated_at: "2026-12-20T12:00:00Z".into(),
                status: "ok".into(),
                message: None,
            },
        ]
    }

    #[test]
    fn formats_absolute_local_reset_clock_across_day_boundaries() {
        // 2026-12-20 20:00:00 +08:00
        let now = ts_utc8("2026-12-20T12:00:00Z");
        // Same day: 20:24
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-20T12:24:01Z"), now, "zh-CN"),
            (Some(25), "20:24".into())
        );
        // Same day: 22:25
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-20T14:25:00Z"), now, "en"),
            (Some(145), "22:25".into())
        );
        // Next day: 明 01:15 / Tmr 01:15
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-20T17:15:00Z"), now, "zh-CN"),
            (Some(315), "明 01:15".into())
        );
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-20T17:15:00Z"), now, "en"),
            (Some(315), "Tmr 01:15".into())
        );
        // Year-end rollover (next day): 2026-12-31 23:30 +08 -> 2027-01-01 01:05 +08
        let nye = ts_utc8("2026-12-31T15:30:00Z");
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-31T17:05:00Z"), nye, "zh-CN"),
            (Some(95), "明 01:05".into())
        );
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-31T17:05:00Z"), nye, "en"),
            (Some(95), "Tmr 01:05".into())
        );
        // Multi-day: 2026-12-24 23:00 +08
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-24T15:00:00Z"), now, "en"),
            (Some(4 * 1440 + 180), "12/24 23:00".into())
        );
        // Past / due
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-20T11:59:00Z"), now, "zh-CN"),
            (Some(0), "即将重置".into())
        );
        assert_eq!(
            format_reset_clock_in_tz(Some("2026-12-20T11:59:00Z"), now, "en"),
            (Some(0), "Soon".into())
        );
        // Missing
        assert_eq!(format_reset_clock_in_tz(None, now, "en"), (None, "--".into()));
    }

    #[test]
    fn builds_card_models_across_sources_and_error_states() {
        let now = ts_utc8("2026-12-20T12:00:00Z");
        let snaps = sample_snapshots();

        let codex_prefs = WidgetPreferences {
            tray_provider: "codex".into(),
            language: "zh-CN".into(),
            cmk75_layer: 5,
            ..WidgetPreferences::default()
        };
        let codex = build_card_model_in_tz(&snaps, &codex_prefs, now);
        assert_eq!(codex.core.brand_badge, "CODEX · 5H");
        assert_eq!(codex.reset_title, "重置时间");
        assert_eq!(codex.reset_value, "22:25");
        assert_eq!(codex.core.secondary_line, "周额度 42%");

        let gemini_prefs = WidgetPreferences {
            tray_provider: "gemini".into(),
            language: "zh-CN".into(),
            cmk75_layer: 5,
            ..WidgetPreferences::default()
        };
        let model = build_card_model_in_tz(&snaps, &gemini_prefs, now);
        assert_eq!(model.core.brand_badge, "GEMINI · 5H");
        assert_eq!(model.core.percent, Some(43));
        assert_eq!(model.core.tier, CardTier::Caution);
        assert_eq!(model.core.status_badge, "预警");
        assert_eq!(model.reset_title, "重置时间");
        assert_eq!(model.reset_value, "明 01:15");
        assert_eq!(model.core.secondary_line, "周额度 88%");

        let pool_3p_prefs = WidgetPreferences {
            tray_provider: "antigravity_3p".into(),
            language: "en".into(),
            ..WidgetPreferences::default()
        };
        let pool_3p = build_card_model_in_tz(&snaps, &pool_3p_prefs, now);
        assert_eq!(pool_3p.core.brand_badge, "CLAUDE/GPT · 5H");
        assert_eq!(pool_3p.core.percent, Some(7));
        assert_eq!(pool_3p.core.tier, CardTier::Critical);
        assert_eq!(pool_3p.core.status_badge, "LOW");
        assert_eq!(pool_3p.reset_title, "RESETS AT");
        assert_eq!(pool_3p.reset_value, "20:24");
        assert_eq!(pool_3p.core.secondary_line, "WK 55%");

        let argon_prefs = WidgetPreferences {
            tray_provider: "gemini_argon_weekly".into(),
            language: "zh-CN".into(),
            ..WidgetPreferences::default()
        };
        let argon = build_card_model_in_tz(&snaps, &argon_prefs, now);
        assert_eq!(argon.core.brand_badge, "ARGON · WK");
        assert_eq!(argon.core.percent, Some(100));
        assert_eq!(argon.core.tier, CardTier::Healthy);
        assert_eq!(argon.reset_value, "12/27 08:00");
        assert_eq!(argon.core.secondary_line, "Gemini 43%");

        let signed_out = vec![ProviderSnapshot::failure_for(
            "gemini",
            "GEMINI",
            "signed_out",
            "Sign in required",
        )];
        let so_model = build_card_model_in_tz(&signed_out, &gemini_prefs, now);
        assert_eq!(so_model.core.percent, None);
        assert_eq!(so_model.core.tier, CardTier::Unknown);
        assert_eq!(so_model.core.status_badge, "未登录");
        assert_eq!(so_model.reset_value, "--");
    }

    #[test]
    fn enforces_flash_wear_cooldown_while_pushing_core_changes_immediately() {
        let now = ts_utc8("2026-12-20T12:00:00Z");
        let snaps = sample_snapshots();
        let prefs = WidgetPreferences {
            tray_provider: "gemini".into(),
            cmk75_sync_mode: "realtime".into(),
            ..WidgetPreferences::default()
        };
        let model = build_card_model_in_tz(&snaps, &prefs, now);
        let t0 = Instant::now();

        assert!(should_push_model(None, None, &model, t0, false));

        let last = PushedRecord {
            core: model.core.clone(),
            reset_value: model.reset_value.clone(),
            pushed_at: t0,
        };
        // Unchanged -> skip (absolute reset clock stays stable between polls)
        assert!(!should_push_model(Some(&last), None, &model, t0 + Duration::from_secs(600), false));

        // Reset-label transition with > 60m remaining -> requires 300s cooldown
        let mut ticked = model.clone();
        ticked.reset_value = "01:15".into();
        ticked.remaining_minutes = Some(221);
        assert!(!should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(299), false));
        assert!(should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(300), false));
        // Manual force always bypasses cooldown
        assert!(should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(1), true));

        // Reset-label transition with <= 10m remaining -> 60s cooldown
        ticked.reset_value = "即将重置".into();
        ticked.remaining_minutes = Some(9);
        assert!(!should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(59), false));
        assert!(should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(60), false));

        // Percentage change -> immediate push (0s cooldown)
        let mut pct_changed = model.clone();
        pct_changed.core.percent = Some(42);
        assert!(should_push_model(Some(&last), None, &pct_changed, t0 + Duration::from_secs(1), false));

        // Failure retry backoff suppresses automatic retries for 60s, but force overrides
        assert!(!should_push_model(None, Some(t0), &model, t0 + Duration::from_secs(30), false));
        assert!(should_push_model(None, Some(t0), &model, t0 + Duration::from_secs(60), false));
        assert!(should_push_model(None, Some(t0), &model, t0 + Duration::from_secs(5), true));
    }

    #[test]
    fn low_frequency_mode_only_pushes_meaningful_changes() {
        let now = ts_utc8("2026-12-20T12:00:00Z");
        let snaps = sample_snapshots();
        let prefs = WidgetPreferences {
            tray_provider: "gemini".into(),
            ..WidgetPreferences::default()
        };
        let model = build_card_model_in_tz(&snaps, &prefs, now);
        assert!(model.low_frequency, "low-frequency mode should be the default");
        let t0 = Instant::now();
        let last = PushedRecord {
            core: model.core.clone(),
            reset_value: model.reset_value.clone(),
            pushed_at: t0,
        };

        // Reset-label change alone: wait for the 30-minute periodic refresh.
        let mut ticked = model.clone();
        ticked.reset_value = "01:15".into();
        ticked.remaining_minutes = Some(9);
        assert!(!should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(29 * 60), false));
        assert!(should_push_model(Some(&last), None, &ticked, t0 + Duration::from_secs(30 * 60), false));

        // Small drift (43 -> 40, same tier): not pushed until the periodic refresh.
        let mut drift = model.clone();
        drift.core.percent = Some(40);
        assert!(!should_push_model(Some(&last), None, &drift, t0 + Duration::from_secs(60), false));

        // A 5-point move pushes immediately.
        let mut step = model.clone();
        step.core.percent = Some(38);
        assert!(should_push_model(Some(&last), None, &step, t0 + Duration::from_secs(60), false));

        // Crossing the 10% threshold changes the tier and pushes immediately.
        let mut tier = model.clone();
        tier.core.percent = Some(9);
        tier.core.tier = CardTier::Critical;
        tier.core.status_badge = "告急".into();
        assert!(should_push_model(Some(&last), None, &tier, t0 + Duration::from_secs(1), false));

        // Unchanged never pushes; manual push always works.
        assert!(!should_push_model(Some(&last), None, &model, t0 + Duration::from_secs(3600), false));
        assert!(should_push_model(Some(&last), None, &drift, t0 + Duration::from_secs(1), true));
    }

    #[test]
    fn encodes_rgb565_col_major_and_hid_packets_accurately() {
        let mut rgba = vec![0u8; SCREEN_WIDTH * SCREEN_HEIGHT * 4];
        // Set (x=0, y=0) to pure red (255, 0, 0) -> 0xF800
        rgba[0] = 255;
        rgba[3] = 255;
        // Set (x=0, y=1) to pure green (0, 255, 0) -> 0x07E0
        let idx_0_1 = SCREEN_WIDTH * 4;
        rgba[idx_0_1 + 1] = 255;
        rgba[idx_0_1 + 3] = 255;
        // Set (x=1, y=0) to pure blue (0, 0, 255) -> 0x001F
        let idx_1_0 = 4;
        rgba[idx_1_0 + 2] = 255;
        rgba[idx_1_0 + 3] = 255;

        let encoded = encode_rgb565_col_major(&rgba);
        assert_eq!(encoded.len(), RGB565_BYTE_LEN);
        assert_eq!(&encoded[0..2], &[0xF8, 0x00]); // (0, 0)
        assert_eq!(&encoded[2..4], &[0x07, 0xE0]); // (0, 1) immediately follows in column-major!
        let col1_offset = SCREEN_HEIGHT * 2;
        assert_eq!(&encoded[col1_offset..col1_offset + 2], &[0x00, 0x1F]); // (1, 0)

        let hs = build_handshake_report(5, RGB565_BYTE_LEN, SCREEN_WIDTH, SCREEN_HEIGHT);
        assert_eq!(hs[0], 0x00);
        assert_eq!(hs[1], 0xA5);
        assert_eq!(hs[2], 4); // Layer 5 -> 0-based index 4
        assert_eq!(hs[3], 1);
        assert_eq!(hs[5], 0x20); // 64800 = 0xFD20
        assert_eq!(hs[6], 0xFD);
        let expected_sum: u32 = hs[1..=7].iter().map(|&b| b as u32).sum();
        assert_eq!(hs[8], 255u8.wrapping_sub((expected_sum & 0xFF) as u8));
        assert_eq!(hs[11], 240);
        assert_eq!(hs[12], 135);

        assert_eq!(TOTAL_PACKETS, 1158);
        let last_len = RGB565_BYTE_LEN - 1157 * CHUNK_PAYLOAD_BYTES;
        assert_eq!(last_len, 8);
        let last_pkt = build_chunk_report(5, 1157, &[0xAA; 8]);
        assert_eq!(last_pkt[1], 0x25);
        assert_eq!(last_pkt[2], 4);
        assert_eq!(last_pkt[5], (1157 & 0xFF) as u8);
        assert_eq!(last_pkt[6], (1157 >> 8) as u8);
        assert_eq!(last_pkt[7], 8);
        assert_eq!(&last_pkt[9..17], &[0xAA; 8]);
        assert_eq!(&last_pkt[17..65], &[0x00; 48]);
    }

    #[test]
    fn renders_non_zero_full_frame_card() {
        let now = ts("2026-12-20T12:00:00Z");
        let snaps = sample_snapshots();
        let prefs = WidgetPreferences {
            tray_provider: "gemini".into(),
            ..WidgetPreferences::default()
        };
        let model = build_card_model(&snaps, &prefs, now);
        let rgba = render_card_rgba(&model);
        assert_eq!(rgba.len(), SCREEN_WIDTH * SCREEN_HEIGHT * 4);
        // Every pixel must have non-zero RGB so CMK75 bounding-box covers full 240x135
        assert!(rgba
            .chunks_exact(4)
            .all(|px| (px[0] | px[1] | px[2]) != 0 && px[3] == 0xFF));
    }

    #[test]
    #[ignore = "dumps visual preview BMPs when CMK75_PREVIEW_DIR is set"]
    fn dump_visual_preview_bmps() {
        let dir = std::env::var("CMK75_PREVIEW_DIR").expect("CMK75_PREVIEW_DIR not set");
        let dir_path = std::path::Path::new(&dir);
        std::fs::create_dir_all(dir_path).unwrap();
        let now = ts_utc8("2026-12-20T12:00:00Z");
        let snaps = sample_snapshots();

        let cases = [
            ("rust-codex-74.bmp", "codex", "zh-CN"),
            ("rust-gemini-43.bmp", "gemini", "zh-CN"),
            ("rust-3p-7.bmp", "antigravity_3p", "zh-CN"),
            ("rust-argon-100.bmp", "gemini_argon_weekly", "zh-CN"),
            ("rust-codex-74-en.bmp", "codex", "en"),
            ("rust-gemini-43-en.bmp", "gemini", "en"),
            ("rust-3p-7-en.bmp", "antigravity_3p", "en"),
            ("rust-argon-100-en.bmp", "gemini_argon_weekly", "en"),
        ];

        for (name, provider, lang) in cases {
            let prefs = WidgetPreferences {
                tray_provider: provider.into(),
                language: lang.into(),
                ..WidgetPreferences::default()
            };
            let model = build_card_model_in_tz(&snaps, &prefs, now);
            let rgba = render_card_rgba(&model);
            let row_stride = SCREEN_WIDTH * 3; // 720, already multiple of 4
            let pixel_bytes = row_stride * SCREEN_HEIGHT;
            let file_size = (54 + pixel_bytes) as u32;
            let mut bmp = Vec::with_capacity(file_size as usize);
            bmp.extend_from_slice(b"BM");
            bmp.extend_from_slice(&file_size.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&54u32.to_le_bytes());
            bmp.extend_from_slice(&40u32.to_le_bytes());
            bmp.extend_from_slice(&(SCREEN_WIDTH as i32).to_le_bytes());
            bmp.extend_from_slice(&(-(SCREEN_HEIGHT as i32)).to_le_bytes());
            bmp.extend_from_slice(&1u16.to_le_bytes());
            bmp.extend_from_slice(&24u16.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
            bmp.extend_from_slice(&2835i32.to_le_bytes());
            bmp.extend_from_slice(&2835i32.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            bmp.extend_from_slice(&0u32.to_le_bytes());
            for px in rgba.chunks_exact(4) {
                bmp.push(px[2]);
                bmp.push(px[1]);
                bmp.push(px[0]);
            }
            std::fs::write(dir_path.join(name), bmp).unwrap();
        }
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "reads live CMK75 USB HID DeviceID without writing flash"]
    fn hardware_probe_cmk75_readonly() {
        let (device_id, led_mode, exclusive, rhythm) = win_hid::probe_cmk75_readonly().unwrap();
        println!(
            "Rust Win32 HID probe OK: device_id={device_id}, led_mode={led_mode:?}, exclusive={exclusive}, rhythm_service={rhythm}"
        );
        assert_eq!(device_id, CMK75_EXPECTED_DEVICE_ID);
    }
}

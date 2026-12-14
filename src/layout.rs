/// Bộ tính toán bố cục khung hình cho TPbrowser:
/// - Thanh Quản lý Tab: Chiều dọc bên tay trái (`VerticalLeft`) hoặc Chiều ngang phía trên (`HorizontalTop`).
/// - Ngăn AI Cowork: Mở rộng bên tay phải (`RightDock`) hoặc Thu gọn thành Bong bóng chat nổi (`BubbleMinimized`).
/// - Vùng trang web: Hiển thị 1 Tab toàn vùng (`SingleTab`) hoặc Chia khung song song (`SplitBsp` - Spiral / Columns).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PaneRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TabOrientation {
    VerticalLeft,
    HorizontalTop,
}

impl TabOrientation {
    pub fn as_str(self) -> &'static str {
        match self {
            TabOrientation::VerticalLeft => "vertical",
            TabOrientation::HorizontalTop => "horizontal",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("horizontal") {
            TabOrientation::HorizontalTop
        } else {
            TabOrientation::VerticalLeft
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            TabOrientation::VerticalLeft => TabOrientation::HorizontalTop,
            TabOrientation::HorizontalTop => TabOrientation::VerticalLeft,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiDisplayMode {
    RightDock,
    FbPopup,
    BubbleMinimized,
}

impl AiDisplayMode {
    pub fn as_str(self) -> &'static str {
        match self {
            AiDisplayMode::RightDock => "dock",
            AiDisplayMode::FbPopup => "popup",
            AiDisplayMode::BubbleMinimized => "bubble",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("bubble") {
            AiDisplayMode::BubbleMinimized
        } else if s.eq_ignore_ascii_case("popup") {
            AiDisplayMode::FbPopup
        } else {
            AiDisplayMode::RightDock
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentViewMode {
    SingleTab,
    SpiralBsp,
    ColumnsBsp,
    RowsBsp,
    Grid2x2,
}

impl ContentViewMode {
    pub fn as_str(self) -> &'static str {
        match self {
            ContentViewMode::SingleTab => "single",
            ContentViewMode::SpiralBsp => "spiral",
            ContentViewMode::ColumnsBsp => "columns",
            ContentViewMode::RowsBsp => "rows",
            ContentViewMode::Grid2x2 => "grid",
        }
    }

    pub fn from_str(s: &str) -> Self {
        if s.eq_ignore_ascii_case("spiral") {
            ContentViewMode::SpiralBsp
        } else if s.eq_ignore_ascii_case("columns") {
            ContentViewMode::ColumnsBsp
        } else if s.eq_ignore_ascii_case("rows") {
            ContentViewMode::RowsBsp
        } else if s.eq_ignore_ascii_case("grid") || s.eq_ignore_ascii_case("grid2x2") {
            ContentViewMode::Grid2x2
        } else {
            ContentViewMode::SingleTab
        }
    }

    pub fn next(self) -> Self {
        match self {
            ContentViewMode::SingleTab => ContentViewMode::ColumnsBsp,
            ContentViewMode::ColumnsBsp => ContentViewMode::RowsBsp,
            ContentViewMode::RowsBsp => ContentViewMode::SpiralBsp,
            ContentViewMode::SpiralBsp => ContentViewMode::Grid2x2,
            ContentViewMode::Grid2x2 => ContentViewMode::SingleTab,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellLayout {
    pub tab_bar: PaneRect,
    pub content_area: PaneRect,
    pub ai_dock: Option<PaneRect>,
}

#[allow(dead_code)]
pub const DEFAULT_LEFT_SIDEBAR_WIDTH: u32 = 228;
pub const MIN_LEFT_SIDEBAR_WIDTH: u32 = 196;
pub const MAX_LEFT_SIDEBAR_WIDTH: u32 = 440;
pub const LEFT_SIDEBAR_COLLAPSED_WIDTH: u32 = 54;
/// Dragging the vertical sidebar below this width enters Compact Mode.
pub const SIDEBAR_COLLAPSE_THRESHOLD: i32 = 60;
#[allow(dead_code)]
pub const TOP_TABBAR_HEIGHT: u32 = 36;
pub const RIGHT_AI_DOCK_WIDTH: u32 = 360;

pub fn compute_shell_layout(
    window_w: u32,
    window_h: u32,
    tab_orientation: TabOrientation,
    sidebar_collapsed: bool,
    sidebar_width: u32,
    ai_mode: AiDisplayMode,
    ai_dock_width: u32,
) -> ShellLayout {
    let safe_w = window_w.max(320);
    let safe_h = window_h.max(240);

    let (tab_bar, rem_x, rem_y, rem_w, rem_h) = match tab_orientation {
        TabOrientation::VerticalLeft => {
            let base_w = sidebar_width.clamp(MIN_LEFT_SIDEBAR_WIDTH, MAX_LEFT_SIDEBAR_WIDTH);
            let side_w = if sidebar_collapsed {
                LEFT_SIDEBAR_COLLAPSED_WIDTH
            } else {
                base_w
            };
            let side_w = side_w.min(safe_w / 2);
            (
                PaneRect {
                    x: 0,
                    y: 0,
                    width: side_w,
                    height: safe_h,
                },
                side_w as i32,
                0,
                safe_w.saturating_sub(side_w),
                safe_h,
            )
        }
        TabOrientation::HorizontalTop => (
            PaneRect {
                x: 0,
                y: 0,
                width: safe_w,
                height: 0,
            },
            0,
            0,
            safe_w,
            safe_h,
        ),
    };

    match ai_mode {
        AiDisplayMode::RightDock => {
            let max_dock = ((rem_w * 3) / 4).max(260);
            let dock_w = ai_dock_width.clamp(260, max_dock).min(rem_w.saturating_sub(180).max(260));
            let content_w = rem_w.saturating_sub(dock_w).max(100);
            let content_area = PaneRect {
                x: rem_x,
                y: rem_y,
                width: content_w,
                height: rem_h,
            };
            let ai_dock = Some(PaneRect {
                x: rem_x + content_w as i32,
                y: rem_y,
                width: dock_w,
                height: rem_h,
            });
            ShellLayout {
                tab_bar,
                content_area,
                ai_dock,
            }
        }
        AiDisplayMode::FbPopup | AiDisplayMode::BubbleMinimized => ShellLayout {
            tab_bar,
            content_area: PaneRect {
                x: rem_x,
                y: rem_y,
                width: rem_w.max(100),
                height: rem_h,
            },
            ai_dock: None,
        },
    }
}

pub const FB_CHAT_HEADER_HEIGHT: u32 = 28;

/// Tính tọa độ cửa sổ chat nổi góc dưới bên phải kiểu Facebook (nằm ngay bên trái 3 nút tròn AI/FB/Zalo)
pub fn compute_fb_chat_popup_rect_with_hdr(
    window_w: u32,
    window_h: u32,
    hdr_h: u32,
) -> (PaneRect, PaneRect) {
    let safe_w = window_w.max(480);
    let safe_h = window_h.max(360);
    let box_w = 392.min(safe_w.saturating_sub(96)).max(280);
    let box_h = 520.min(safe_h.saturating_sub(44)).max(260);
    let box_x = (safe_w as i32) - (box_w as i32) - 98;
    let box_y = (safe_h as i32) - (box_h as i32) - 18;
    let clamped_hdr = hdr_h.min(box_h / 2);
    (
        PaneRect {
            x: box_x.max(8),
            y: box_y.max(8),
            width: box_w,
            height: clamped_hdr,
        },
        PaneRect {
            x: box_x.max(8),
            y: box_y.max(8) + clamped_hdr as i32,
            width: box_w,
            height: box_h.saturating_sub(clamped_hdr).max(160),
        },
    )
}

#[allow(dead_code)]
pub fn compute_fb_chat_popup_rect(window_w: u32, window_h: u32) -> (PaneRect, PaneRect) {
    compute_fb_chat_popup_rect_with_hdr(window_w, window_h, FB_CHAT_HEADER_HEIGHT)
}

/// Tính tọa độ cho các Tab bên trong `content_area` khi bật chế độ Chia khung BSP (Spiral hoặc Columns)
pub fn compute_content_panes(
    area: PaneRect,
    view_mode: ContentViewMode,
    count: usize,
    master_ratio: f32,
    gap: u32,
) -> Vec<PaneRect> {
    if count == 0 {
        return Vec::new();
    }
    if count == 1 || view_mode == ContentViewMode::SingleTab {
        return vec![area];
    }

    match view_mode {
        ContentViewMode::SingleTab => vec![area],
        ContentViewMode::ColumnsBsp => compute_columns_in_area(area, count, master_ratio, gap),
        ContentViewMode::RowsBsp => compute_rows_in_area(area, count, master_ratio, gap),
        ContentViewMode::SpiralBsp => compute_spiral_in_area(area, count, master_ratio, gap),
        ContentViewMode::Grid2x2 => compute_grid_in_area(area, count, master_ratio, gap),
    }
}

pub fn compute_grid_in_area(
    area: PaneRect,
    count: usize,
    master_ratio: f32,
    gap: u32,
) -> Vec<PaneRect> {
    if count <= 1 {
        return if count == 0 { Vec::new() } else { vec![area] };
    }
    if count == 2 {
        return compute_columns_in_area(area, 2, master_ratio, gap);
    }
    let ratio = master_ratio.clamp(0.25, 0.75);
    let avail_h = area.height.saturating_sub(gap).max(80);
    let top_h = ((avail_h as f32) * ratio)
        .round()
        .clamp(40.0, avail_h.saturating_sub(40) as f32) as u32;
    let bot_h = avail_h.saturating_sub(top_h).max(40);
    let top_row = PaneRect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: top_h,
    };
    let bot_row = PaneRect {
        x: area.x,
        y: area.y + (top_h + gap) as i32,
        width: area.width,
        height: bot_h,
    };
    let mut top_panes = compute_columns_in_area(top_row, 2, master_ratio, gap);
    if count == 3 {
        top_panes.push(bot_row);
        return top_panes;
    }
    let bot_panes = compute_columns_in_area(bot_row, count - 2, master_ratio, gap);
    top_panes.extend(bot_panes);
    top_panes
}

pub fn compute_split_resizer_rect(
    area: PaneRect,
    view_mode: ContentViewMode,
    count: usize,
    master_ratio: f32,
    gap: u32,
) -> Option<(PaneRect, bool)> {
    if count < 2 || view_mode == ContentViewMode::SingleTab {
        return None;
    }
    let horizontal_drag = match view_mode {
        ContentViewMode::ColumnsBsp | ContentViewMode::SpiralBsp => true,
        ContentViewMode::RowsBsp => false,
        ContentViewMode::Grid2x2 => count == 2,
        ContentViewMode::SingleTab => return None,
    };
    if matches!(view_mode, ContentViewMode::ColumnsBsp | ContentViewMode::RowsBsp) && count != 2 {
        return None;
    }
    let panes = compute_content_panes(area, view_mode, count, master_ratio, gap);
    let first = panes.first()?;
    let bar = 6u32;
    if horizontal_drag {
        let mid_x = first.x + first.width as i32 + (gap as i32 / 2);
        Some((
            PaneRect {
                x: (mid_x - (bar as i32 / 2)).max(area.x),
                y: area.y,
                width: bar,
                height: area.height.max(80),
            },
            true,
        ))
    } else {
        let mid_y = first.y + first.height as i32 + (gap as i32 / 2);
        Some((
            PaneRect {
                x: area.x,
                y: (mid_y - (bar as i32 / 2)).max(area.y),
                width: area.width.max(80),
                height: bar,
            },
            false,
        ))
    }
}

pub fn compute_rows_in_area(area: PaneRect, count: usize, master_ratio: f32, gap: u32) -> Vec<PaneRect> {
    if count == 2 {
        let ratio = master_ratio.clamp(0.25, 0.75);
        let avail_h = area.height.saturating_sub(gap).max(80);
        let first_h = ((avail_h as f32) * ratio).round() as u32;
        let first_h = first_h.max(40).min(avail_h.saturating_sub(40));
        let second_h = avail_h.saturating_sub(first_h).max(40);
        return vec![
            PaneRect {
                x: area.x,
                y: area.y,
                width: area.width,
                height: first_h,
            },
            PaneRect {
                x: area.x,
                y: area.y + (first_h + gap) as i32,
                width: area.width,
                height: second_h,
            },
        ];
    }
    let total_gap = gap.saturating_mul((count.saturating_sub(1)) as u32);
    let avail_h = area.height.saturating_sub(total_gap).max(count as u32 * 40);
    let row_h = avail_h / (count as u32);

    let mut out = Vec::with_capacity(count);
    let mut cur_y = area.y;
    for i in 0..count {
        let h = if i == count - 1 {
            ((area.y + area.height as i32) - cur_y).max(40) as u32
        } else {
            row_h
        };
        out.push(PaneRect {
            x: area.x,
            y: cur_y,
            width: area.width,
            height: h,
        });
        cur_y += (h + gap) as i32;
    }
    out
}

pub fn compute_columns_in_area(area: PaneRect, count: usize, master_ratio: f32, gap: u32) -> Vec<PaneRect> {
    if count == 2 {
        let ratio = master_ratio.clamp(0.25, 0.75);
        let avail_w = area.width.saturating_sub(gap).max(80);
        let first_w = ((avail_w as f32) * ratio).round() as u32;
        let first_w = first_w.max(40).min(avail_w.saturating_sub(40));
        let second_w = avail_w.saturating_sub(first_w).max(40);
        return vec![
            PaneRect {
                x: area.x,
                y: area.y,
                width: first_w,
                height: area.height,
            },
            PaneRect {
                x: area.x + (first_w + gap) as i32,
                y: area.y,
                width: second_w,
                height: area.height,
            },
        ];
    }
    let total_gap = gap.saturating_mul((count.saturating_sub(1)) as u32);
    let avail_w = area.width.saturating_sub(total_gap).max(count as u32 * 40);
    let col_w = avail_w / (count as u32);

    let mut out = Vec::with_capacity(count);
    let mut cur_x = area.x;
    for i in 0..count {
        let w = if i == count - 1 {
            ((area.x + area.width as i32) - cur_x).max(40) as u32
        } else {
            col_w
        };
        out.push(PaneRect {
            x: cur_x,
            y: area.y,
            width: w,
            height: area.height,
        });
        cur_x += (w + gap) as i32;
    }
    out
}

pub fn compute_spiral_in_area(
    area: PaneRect,
    count: usize,
    master_ratio: f32,
    gap: u32,
) -> Vec<PaneRect> {
    let clamped_ratio = master_ratio.clamp(0.25, 0.75);
    let mut rects = Vec::with_capacity(count);
    let mut rem = area;

    for i in 0..count {
        if i == count - 1 {
            rects.push(rem);
            break;
        }
        let ratio = if i == 0 { clamped_ratio } else { 0.5 };
        match i % 4 {
            0 => {
                let avail_w = rem.width.saturating_sub(gap);
                let left_w = ((avail_w as f32) * ratio).round() as u32;
                let left_w = left_w.max(40).min(avail_w.saturating_sub(40));
                let right_w = avail_w.saturating_sub(left_w);
                rects.push(PaneRect {
                    x: rem.x,
                    y: rem.y,
                    width: left_w,
                    height: rem.height,
                });
                rem.x += (left_w + gap) as i32;
                rem.width = right_w;
            }
            1 => {
                let avail_h = rem.height.saturating_sub(gap);
                let top_h = ((avail_h as f32) * ratio).round() as u32;
                let top_h = top_h.max(40).min(avail_h.saturating_sub(40));
                let bottom_h = avail_h.saturating_sub(top_h);
                rects.push(PaneRect {
                    x: rem.x,
                    y: rem.y,
                    width: rem.width,
                    height: top_h,
                });
                rem.y += (top_h + gap) as i32;
                rem.height = bottom_h;
            }
            2 => {
                let avail_w = rem.width.saturating_sub(gap);
                let right_w = ((avail_w as f32) * ratio).round() as u32;
                let right_w = right_w.max(40).min(avail_w.saturating_sub(40));
                let left_w = avail_w.saturating_sub(right_w);
                rects.push(PaneRect {
                    x: rem.x + (left_w + gap) as i32,
                    y: rem.y,
                    width: right_w,
                    height: rem.height,
                });
                rem.width = left_w;
            }
            _ => {
                let avail_h = rem.height.saturating_sub(gap);
                let bottom_h = ((avail_h as f32) * ratio).round() as u32;
                let bottom_h = bottom_h.max(40).min(avail_h.saturating_sub(40));
                let top_h = avail_h.saturating_sub(bottom_h);
                rects.push(PaneRect {
                    x: rem.x,
                    y: rem.y + (top_h + gap) as i32,
                    width: rem.width,
                    height: bottom_h,
                });
                rem.height = top_h;
            }
        }
    }
    rects
}

pub const GLANCE_HEADER_HEIGHT: u32 = 38;
pub const GLANCE_RAIL_WIDTH: u32 = 52;
pub const GLANCE_RAIL_GAP: u32 = 10;
pub const GLANCE_TOP_PILL_HEIGHT: u32 = 36;
pub const GLANCE_TOP_PILL_GAP: u32 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GlanceRailLayout {
    pub backdrop: PaneRect,
    pub top_pill: PaneRect,
    pub body: PaneRect,
    pub rail: PaneRect,
}

/// Tính 4 vùng rời nhau cho Zen Glance kiểu Floating Rail (Phương án B):
/// backdrop toàn cửa sổ, viên thuốc URL nổi phía trên thẻ, thân web bo góc ở giữa,
/// và cột nút tròn nổi (Floating Rail) sát cạnh phải thẻ.
pub fn compute_glance_rail_layout(window_w: u32, window_h: u32, wide: bool) -> GlanceRailLayout {
    let safe_w = window_w.max(320);
    let safe_h = window_h.max(240);

    let rail_reserve = GLANCE_RAIL_WIDTH + GLANCE_RAIL_GAP + 14;
    let top_reserve = GLANCE_TOP_PILL_HEIGHT + GLANCE_TOP_PILL_GAP + 14;
    let max_body_w = safe_w.saturating_sub(rail_reserve + 12).max(240);
    let max_body_h = safe_h.saturating_sub(top_reserve + 12).max(160);

    let (pct_w, max_w_cap, pct_h, max_h_cap) = if wide {
        (0.88, 1380, 0.88, 920)
    } else {
        (0.78, 1080, 0.80, 780)
    };

    let body_w = ((safe_w as f32) * pct_w).round() as u32;
    let body_w = body_w.clamp(240, max_w_cap).min(max_body_w);
    let body_h = ((safe_h as f32) * pct_h).round() as u32;
    let body_h = body_h.clamp(160, max_h_cap).min(max_body_h);

    let group_w = body_w + GLANCE_RAIL_GAP + GLANCE_RAIL_WIDTH;
    let group_h = GLANCE_TOP_PILL_HEIGHT + GLANCE_TOP_PILL_GAP + body_h;

    let body_x = ((safe_w as i32 - group_w as i32) / 2).max(12);
    let top_y = ((safe_h as i32 - group_h as i32) / 2).max(10);
    let body_y = top_y + GLANCE_TOP_PILL_HEIGHT as i32 + GLANCE_TOP_PILL_GAP as i32;
    let rail_x = (body_x + body_w as i32 + GLANCE_RAIL_GAP as i32)
        .min((safe_w as i32 - GLANCE_RAIL_WIDTH as i32 - 4).max(0));

    GlanceRailLayout {
        backdrop: PaneRect {
            x: 0,
            y: 0,
            width: safe_w,
            height: safe_h,
        },
        top_pill: PaneRect {
            x: body_x,
            y: top_y,
            width: body_w,
            height: GLANCE_TOP_PILL_HEIGHT,
        },
        body: PaneRect {
            x: body_x,
            y: body_y,
            width: body_w,
            height: body_h,
        },
        rail: PaneRect {
            x: rail_x,
            y: body_y,
            width: GLANCE_RAIL_WIDTH,
            height: body_h.min(396),
        },
    }
}

fn build_glance_card_rects(
    safe_w: u32,
    safe_h: u32,
    card_w: u32,
    card_h: u32,
    card_x: i32,
    card_y: i32,
) -> (PaneRect, PaneRect, PaneRect) {
    let backdrop = PaneRect {
        x: 0,
        y: 0,
        width: safe_w,
        height: safe_h,
    };
    let header = PaneRect {
        x: card_x,
        y: card_y,
        width: card_w,
        height: GLANCE_HEADER_HEIGHT.min(card_h),
    };
    let body = PaneRect {
        x: card_x,
        y: card_y + header.height as i32,
        width: card_w,
        height: card_h.saturating_sub(header.height).max(80),
    };
    (backdrop, header, body)
}

/// Tính 3 vùng cho Zen Glance (Xem Nhanh Nổi): màn nền mờ toàn cửa sổ (backdrop),
/// thanh tiêu đề thẻ nổi (header) và phần nội dung trang web (body) — thẻ căn giữa,
/// tối đa 960x720, tối thiểu chiếm 60% kích thước cửa sổ hiện tại.
pub fn compute_glance_rects(window_w: u32, window_h: u32) -> (PaneRect, PaneRect, PaneRect) {
    let safe_w = window_w.max(320);
    let safe_h = window_h.max(240);

    let card_w = ((safe_w as f32) * 0.8).round() as u32;
    let card_w = card_w.clamp(320, 960).min(safe_w.saturating_sub(24));
    let card_h = ((safe_h as f32) * 0.8).round() as u32;
    let card_h = card_h.clamp(240, 720).min(safe_h.saturating_sub(24));

    let card_x = ((safe_w as i32) - (card_w as i32)) / 2;
    let card_y = ((safe_h as i32) - (card_h as i32)) / 2;

    build_glance_card_rects(safe_w, safe_h, card_w, card_h, card_x, card_y)
}

/// Tính 3 vùng cho khung Popup Extension theo kích thước thật của extension (vd: Proton Pass
/// 600x430, extension popup ~360x480), neo gần nơi bấm: góc dưới trái cạnh Sidebar ở Tab Dọc hoặc góc trên
/// phải dưới thanh tiêu đề ở Tab Ngang.
pub fn compute_extension_popup_rects(
    window_w: u32,
    window_h: u32,
    preferred_w: u32,
    preferred_h: u32,
    anchor_bottom_left: bool,
    sidebar_w: u32,
) -> (PaneRect, PaneRect, PaneRect) {
    let safe_w = window_w.max(320);
    let safe_h = window_h.max(240);

    let max_w = safe_w.saturating_sub(24).max(300);
    let max_h = safe_h.saturating_sub(24).max(220);
    let target_w = if preferred_w > 0 { preferred_w.clamp(320, 760) } else { 412 };
    let target_body_h = if preferred_h > 0 { preferred_h.clamp(220, 680) } else { 520 };
    let card_w = target_w.min(max_w);
    let card_h = (target_body_h + GLANCE_HEADER_HEIGHT).min(max_h);

    let (card_x, card_y) = if anchor_bottom_left {
        let x_left = (sidebar_w as i32 + 12)
            .min((safe_w as i32 - card_w as i32 - 12).max(12))
            .max(12);
        let y_bottom = (safe_h as i32 - card_h as i32 - 14).max(12);
        (x_left, y_bottom)
    } else {
        let x_right = (safe_w as i32 - card_w as i32 - 18).max(12);
        let y_top = 46i32.min((safe_h as i32 - card_h as i32 - 12).max(10));
        (x_right, y_top)
    };

    build_glance_card_rects(safe_w, safe_h, card_w, card_h, card_x, card_y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vertical_left_with_right_ai_dock() {
        let layout = compute_shell_layout(
            1440,
            900,
            TabOrientation::VerticalLeft,
            false,
            DEFAULT_LEFT_SIDEBAR_WIDTH,
            AiDisplayMode::RightDock,
            RIGHT_AI_DOCK_WIDTH,
        );
        assert_eq!(layout.tab_bar.x, 0);
        assert_eq!(layout.tab_bar.width, DEFAULT_LEFT_SIDEBAR_WIDTH);
        assert_eq!(layout.tab_bar.height, 900);

        let ai = layout.ai_dock.expect("AI dock should be present");
        assert_eq!(ai.width, RIGHT_AI_DOCK_WIDTH);
        assert_eq!(layout.content_area.x, DEFAULT_LEFT_SIDEBAR_WIDTH as i32);
        assert_eq!(
            layout.content_area.width + DEFAULT_LEFT_SIDEBAR_WIDTH + RIGHT_AI_DOCK_WIDTH,
            1440
        );
    }

    #[test]
    fn test_horizontal_top_with_minimized_bubble() {
        let layout = compute_shell_layout(
            1440,
            900,
            TabOrientation::HorizontalTop,
            false,
            DEFAULT_LEFT_SIDEBAR_WIDTH,
            AiDisplayMode::BubbleMinimized,
            RIGHT_AI_DOCK_WIDTH,
        );
        assert_eq!(layout.tab_bar.x, 0);
        assert_eq!(layout.tab_bar.y, 0);
        assert_eq!(layout.tab_bar.width, 1440);
        assert_eq!(layout.tab_bar.height, 0);
        assert!(layout.ai_dock.is_none());
        assert_eq!(layout.content_area.x, 0);
        assert_eq!(layout.content_area.y, 0);
        assert_eq!(layout.content_area.width, 1440);
        assert_eq!(layout.content_area.height, 900);
    }

    #[test]
    fn test_spiral_split_inside_content_area() {
        let area = PaneRect {
            x: 228,
            y: 0,
            width: 1212,
            height: 900,
        };
        let rects = compute_content_panes(area, ContentViewMode::SpiralBsp, 3, 0.55, 4);
        assert_eq!(rects.len(), 3);
        assert_eq!(rects[0].x, 228);
        assert!(rects[1].x > rects[0].x);
        assert!(rects[2].y > rects[1].y);
    }

    #[test]
    fn test_fb_chat_popup_rect_bounds() {
        let (hdr, body) = compute_fb_chat_popup_rect(1480, 900);
        assert_eq!(hdr.width, body.width);
        assert_eq!(hdr.height, FB_CHAT_HEADER_HEIGHT);
        assert_eq!(body.y, hdr.y + FB_CHAT_HEADER_HEIGHT as i32);
        assert!(hdr.x + (hdr.width as i32) <= 1480 - 80);
    }

    #[test]
    fn test_glance_rects_centered_and_clamped() {
        let (backdrop, header, body) = compute_glance_rects(1440, 900);
        assert_eq!(backdrop.width, 1440);
        assert_eq!(backdrop.height, 900);
        assert_eq!(header.width, body.width);
        assert_eq!(header.height, GLANCE_HEADER_HEIGHT);
        assert_eq!(body.y, header.y + GLANCE_HEADER_HEIGHT as i32);
        // Card phải nằm căn giữa cửa sổ
        assert!(header.x > 0 && header.x < 1440);
        assert!(header.width <= 960);

        // Cửa sổ rất nhỏ vẫn phải có kích thước tối thiểu hợp lệ, không âm
        let (small_bd, small_hdr, small_body) = compute_glance_rects(320, 240);
        assert_eq!(small_bd.width, 320);
        assert!(small_hdr.width <= 320);
        assert!(small_body.height > 0);
    }

    #[test]
    fn test_glance_rail_layout_disjoint_and_wide() {
        let std_l = compute_glance_rail_layout(1440, 900, false);
        let wide_l = compute_glance_rail_layout(1440, 900, true);
        assert!(wide_l.body.width > std_l.body.width);
        assert!(wide_l.body.height > std_l.body.height);
        // Top pill, body, and rail must not overlap
        assert!(std_l.top_pill.y + std_l.top_pill.height as i32 <= std_l.body.y);
        assert!(std_l.body.x + std_l.body.width as i32 <= std_l.rail.x);
        assert!(std_l.rail.x + std_l.rail.width as i32 <= 1440);
    }

    #[test]
    fn test_rows_split_inside_content_area() {
        let area = PaneRect {
            x: 0,
            y: 0,
            width: 1000,
            height: 800,
        };
        let rects = compute_content_panes(area, ContentViewMode::RowsBsp, 2, 0.5, 4);
        assert_eq!(rects.len(), 2);
        assert_eq!(rects[0].x, 0);
        assert_eq!(rects[0].width, 1000);
        assert_eq!(rects[1].x, 0);
        assert_eq!(rects[1].width, 1000);
        assert!(rects[1].y > rects[0].y);
    }

    #[test]
    fn test_extension_popup_rects_top_right_and_bottom_left() {
        let (bd, hdr, body) = compute_extension_popup_rects(1440, 900, 600, 430, false, 212);
        assert_eq!(bd.width, 1440);
        assert_eq!(hdr.width, 600);
        assert_eq!(hdr.width, body.width);
        assert_eq!(body.height, 430);
        assert!(hdr.x > 800);
        assert_eq!(hdr.y, 46);

        let (_bd2, hdr2, body2) = compute_extension_popup_rects(1440, 900, 600, 430, true, 212);
        assert_eq!(hdr2.x, 224);
        assert!(hdr2.y > 400);
        assert_eq!(body2.height, 430);
    }

    #[test]
    fn test_grid_2x2_and_triple_split_bounds() {
        let area = PaneRect {
            x: 200,
            y: 40,
            width: 1200,
            height: 800,
        };
        let triple = compute_content_panes(area, ContentViewMode::Grid2x2, 3, 0.5, 4);
        assert_eq!(triple.len(), 3);
        assert_eq!(triple[0].x, 200);
        assert!(triple[1].x > triple[0].x);
        assert!(triple[2].y > triple[0].y);
        assert_eq!(triple[2].width, 1200);

        let quad = compute_content_panes(area, ContentViewMode::Grid2x2, 4, 0.5, 4);
        assert_eq!(quad.len(), 4);
        assert_eq!(quad[0].x, 200);
        assert_eq!(quad[2].x, 200);
        assert!(quad[1].x > quad[0].x);
        assert!(quad[3].x > quad[2].x);
        assert!(quad[2].y > quad[0].y);
        assert!(quad[3].y > quad[1].y);
    }

    #[test]
    fn test_split_resizer_rect_covers_columns_rows_and_grid() {
        let area = PaneRect { x: 200, y: 40, width: 1000, height: 700 };
        assert!(compute_split_resizer_rect(area, ContentViewMode::SingleTab, 2, 0.5, 6).is_none());
        let (col_r, col_x) = compute_split_resizer_rect(area, ContentViewMode::ColumnsBsp, 2, 0.5, 6).unwrap();
        assert!(col_x);
        assert_eq!(col_r.width, 6);
        assert_eq!(col_r.height, 700);
        let (row_r, row_x) = compute_split_resizer_rect(area, ContentViewMode::RowsBsp, 2, 0.5, 6).unwrap();
        assert!(!row_x);
        assert_eq!(row_r.height, 6);
        assert_eq!(row_r.width, 1000);
        let (grid_r, grid_x) = compute_split_resizer_rect(area, ContentViewMode::Grid2x2, 4, 0.5, 6).unwrap();
        assert!(!grid_x);
        assert_eq!(grid_r.height, 6);
    }
}

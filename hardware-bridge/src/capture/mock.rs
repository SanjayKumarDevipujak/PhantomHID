use image::{Rgb, RgbImage};

use crate::capture::MockScenario;
use crate::state::MockScreenState;

pub const MOCK_WIDTH: u32 = 1280;
pub const MOCK_HEIGHT: u32 = 720;

/// Renders a 1280x720 synthetic frame reflecting the current MockScreenState.
pub fn render_mock_frame(state: &MockScreenState) -> RgbImage {
    let mut img = RgbImage::new(MOCK_WIDTH, MOCK_HEIGHT);

    match state.scenario {
        MockScenario::BlackScreen => {
            fill_rect(&mut img, 0, 0, MOCK_WIDTH, MOCK_HEIGHT, Rgb([1, 1, 1]));
            return img;
        }
        MockScenario::NoSignal => {
            render_no_signal(&mut img);
            return img;
        }
        MockScenario::BiosMenu => render_bios_menu(&mut img, state),
        MockScenario::OsDesktop => render_os_desktop(&mut img, state),
        MockScenario::HmiAlive | MockScenario::HmiFrozenOs => render_hmi(&mut img, state),
    }

    // Draw cursor reticle (except on no_signal / black_screen)
    let cx = ((state.cursor_x.min(1000) as u32) * MOCK_WIDTH) / 1000;
    let cy = ((state.cursor_y.min(1000) as u32) * MOCK_HEIGHT) / 1000;
    draw_cursor(&mut img, cx as i32, cy as i32);

    img
}

fn render_no_signal(img: &mut RgbImage) {
    let bars = [
        Rgb([192, 192, 192]),
        Rgb([192, 192, 0]),
        Rgb([0, 192, 192]),
        Rgb([0, 192, 0]),
        Rgb([192, 0, 192]),
        Rgb([192, 0, 0]),
        Rgb([0, 0, 192]),
    ];
    let bar_w = MOCK_WIDTH / bars.len() as u32;
    for (i, color) in bars.iter().enumerate() {
        let x = i as u32 * bar_w;
        let w = if i == bars.len() - 1 { MOCK_WIDTH - x } else { bar_w };
        fill_rect(img, x, 0, w, MOCK_HEIGHT, *color);
    }
    fill_rect(img, 410, 290, 460, 140, Rgb([12, 12, 14]));
    draw_rect_outline(img, 410, 290, 460, 140, Rgb([239, 68, 68]));
    draw_text(img, 475, 332, "NO HDMI SIGNAL", 4, Rgb([239, 68, 68]));
    draw_text(img, 465, 385, "CHECK TARGET VIDEO LINK", 2, Rgb([200, 200, 205]));
}

fn render_bios_menu(img: &mut RgbImage, state: &MockScreenState) {
    fill_rect(img, 0, 0, MOCK_WIDTH, MOCK_HEIGHT, Rgb([10, 22, 56]));
    fill_rect(img, 0, 0, MOCK_WIDTH, 56, Rgb([20, 42, 98]));
    draw_text(img, 32, 18, "PHANTOM UEFI BIOS UTILITY - V2.4", 3, Rgb([245, 245, 250]));

    let tabs = ["MAIN", "BOOT", "SECURITY", "EXIT"];
    for (i, tab) in tabs.iter().enumerate() {
        let tx = 32 + (i as u32) * 180;
        let active = i == state.bios_tab;
        let bg = if active { Rgb([245, 158, 11]) } else { Rgb([26, 52, 118]) };
        let fg = if active { Rgb([10, 10, 12]) } else { Rgb([220, 225, 235]) };
        fill_rect(img, tx, 68, 165, 42, bg);
        draw_text(img, tx + 20, 81, tab, 2, fg);
    }

    draw_rect_outline(img, 32, 126, 1216, 520, Rgb([120, 150, 210]));
    let items = [
        "1. BOOT OPTION #1      [NVME0: LINUX_ROOT]",
        "2. BOOT OPTION #2      [USB: PHANTOM_RESCUE]",
        "3. SECURE BOOT         [DISABLED]",
        "4. FAST BOOT           [ENABLED]",
        "5. SAVE CHANGES & EXIT [PRESS F10]",
    ];
    for (i, item) in items.iter().enumerate() {
        let ry = 160 + (i as u32) * 68;
        let selected = i == state.bios_row;
        if selected {
            fill_rect(img, 54, ry - 8, 1170, 46, Rgb([245, 158, 11]));
            draw_text(img, 72, ry + 6, item, 2, Rgb([10, 10, 12]));
        } else {
            draw_text(img, 72, ry + 6, item, 2, Rgb([225, 232, 245]));
        }
    }

    draw_text(
        img,
        48,
        668,
        &format!("F10: SAVE & EXIT   ESC: BACK   LAST: {}", state.last_event),
        2,
        Rgb([180, 195, 220]),
    );

    if state.bios_modal_open {
        fill_rect(img, 340, 220, 600, 240, Rgb([18, 22, 32]));
        draw_rect_outline(img, 340, 220, 600, 240, Rgb([245, 158, 11]));
        draw_text(img, 380, 256, "SAVE CONFIGURATION & EXIT?", 3, Rgb([245, 158, 11]));
        draw_text(img, 380, 315, "THIS WILL REBOOT THE TARGET.", 2, Rgb([230, 230, 235]));
        fill_rect(img, 410, 380, 180, 48, Rgb([16, 185, 129]));
        draw_text(img, 455, 396, "[ YES ]", 2, Rgb([10, 10, 12]));
        fill_rect(img, 670, 380, 180, 48, Rgb([239, 68, 68]));
        draw_text(img, 718, 396, "[ NO ]", 2, Rgb([250, 250, 250]));
    }
}

fn render_os_desktop(img: &mut RgbImage, state: &MockScreenState) {
    fill_rect(img, 0, 0, MOCK_WIDTH, MOCK_HEIGHT, Rgb([18, 24, 34]));
    fill_rect(img, 0, 672, MOCK_WIDTH, 48, Rgb([12, 14, 18]));
    draw_text(img, 24, 688, "PHANTOM-OS RECOVERY SHELL   |   TTY0", 2, Rgb([16, 185, 129]));

    // Installer / Recovery Window
    fill_rect(img, 180, 90, 920, 520, Rgb([24, 28, 36]));
    fill_rect(img, 180, 90, 920, 44, Rgb([38, 44, 56]));
    draw_text(img, 200, 104, "SYSTEM RECOVERY & DISK UTILITY", 2, Rgb([245, 245, 250]));

    draw_text(img, 220, 175, "TARGET DISK: /DEV/NVME0N1 (256 GB)", 2, Rgb([210, 215, 225]));
    draw_text(img, 220, 215, "STATUS: READY FOR RECOVERY ACTION", 2, Rgb([16, 185, 129]));

    // Buttons
    fill_rect(img, 220, 290, 240, 54, Rgb([37, 99, 235]));
    draw_text(img, 248, 309, "REPAIR BOOT", 2, Rgb([250, 250, 250]));

    fill_rect(img, 500, 290, 240, 54, Rgb([239, 68, 68]));
    draw_text(img, 530, 309, "FORMAT DISK", 2, Rgb([250, 250, 250]));

    fill_rect(img, 780, 290, 240, 54, Rgb([63, 63, 70]));
    draw_text(img, 845, 309, "CANCEL", 2, Rgb([250, 250, 250]));

    // Typed terminal buffer
    fill_rect(img, 220, 390, 800, 180, Rgb([9, 9, 11]));
    draw_rect_outline(img, 220, 390, 800, 180, Rgb([63, 63, 70]));
    draw_text(img, 240, 415, &format!("CMD> {}", state.typed_buffer), 2, Rgb([245, 158, 11]));
    draw_text(img, 240, 460, &format!("LAST HID: {}", state.last_event), 2, Rgb([160, 165, 175]));

    if state.os_format_confirm {
        fill_rect(img, 360, 230, 560, 220, Rgb([18, 18, 22]));
        draw_rect_outline(img, 360, 230, 560, 220, Rgb([239, 68, 68]));
        draw_text(img, 390, 265, "WARNING: ERASE ALL DATA?", 3, Rgb([239, 68, 68]));
        draw_text(img, 390, 325, "CONFIRM FORMAT /DEV/NVME0N1", 2, Rgb([230, 230, 235]));
    }
}

fn render_hmi(img: &mut RgbImage, state: &MockScreenState) {
    fill_rect(img, 0, 0, MOCK_WIDTH, MOCK_HEIGHT, Rgb([15, 17, 21]));
    fill_rect(img, 0, 0, MOCK_WIDTH, 60, Rgb([24, 27, 34]));
    draw_text(img, 28, 20, "INDUSTRIAL HMI // LINE-04 COOLANT CONTROLLER", 3, Rgb([245, 158, 11]));

    // Status cards
    let pump_color = if state.hmi_pump_on { Rgb([16, 185, 129]) } else { Rgb([239, 68, 68]) };
    fill_rect(img, 60, 110, 360, 180, Rgb([24, 27, 34]));
    draw_rect_outline(img, 60, 110, 360, 180, pump_color);
    draw_text(img, 90, 140, "MAIN PUMP 01", 2, Rgb([200, 205, 215]));
    draw_text(
        img,
        90,
        195,
        if state.hmi_pump_on { "STATE: RUNNING" } else { "STATE: STOPPED" },
        3,
        pump_color,
    );

    let valve_color = if state.hmi_valve_open { Rgb([16, 185, 129]) } else { Rgb([245, 158, 11]) };
    fill_rect(img, 460, 110, 360, 180, Rgb([24, 27, 34]));
    draw_rect_outline(img, 460, 110, 360, 180, valve_color);
    draw_text(img, 490, 140, "INTAKE VALVE A", 2, Rgb([200, 205, 215]));
    draw_text(
        img,
        490,
        195,
        if state.hmi_valve_open { "STATE: OPEN" } else { "STATE: CLOSED" },
        3,
        valve_color,
    );

    let alarm_color = if state.hmi_alarm_active { Rgb([239, 68, 68]) } else { Rgb([16, 185, 129]) };
    fill_rect(img, 860, 110, 360, 180, Rgb([24, 27, 34]));
    draw_rect_outline(img, 860, 110, 360, 180, alarm_color);
    draw_text(img, 890, 140, "THERMAL ALARM", 2, Rgb([200, 205, 215]));
    draw_text(
        img,
        890,
        195,
        if state.hmi_alarm_active { "FAULT: ACTIVE" } else { "CLEAR: NOMINAL" },
        3,
        alarm_color,
    );

    // Interactive HMI buttons
    fill_rect(img, 60, 360, 340, 84, Rgb([37, 99, 235]));
    draw_text(img, 115, 393, "TOGGLE PUMP 01", 2, Rgb([250, 250, 250]));

    fill_rect(img, 470, 360, 340, 84, Rgb([245, 158, 11]));
    draw_text(img, 520, 393, "TOGGLE VALVE A", 2, Rgb([10, 10, 12]));

    fill_rect(img, 880, 360, 340, 84, Rgb([239, 68, 68]));
    draw_text(img, 945, 393, "RESET ALARM", 2, Rgb([250, 250, 250]));

    let mode_label = if matches!(state.scenario, MockScenario::HmiFrozenOs) {
        "OS STATUS: FROZEN (NO INPUT REACTION)"
    } else {
        "OS STATUS: ALIVE (HID RESPONSIVE)"
    };
    draw_text(img, 60, 520, mode_label, 2, Rgb([160, 165, 175]));
    draw_text(
        img,
        60,
        565,
        &format!("INTERACTIONS: {}   LAST: {}", state.interaction_count, state.last_event),
        2,
        Rgb([6, 182, 212]),
    );
}

fn fill_rect(img: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, color: Rgb<u8>) {
    let x_end = (x + w).min(MOCK_WIDTH);
    let y_end = (y + h).min(MOCK_HEIGHT);
    for py in y..y_end {
        for px in x..x_end {
            img.put_pixel(px, py, color);
        }
    }
}

fn draw_rect_outline(img: &mut RgbImage, x: u32, y: u32, w: u32, h: u32, color: Rgb<u8>) {
    fill_rect(img, x, y, w, 2, color);
    fill_rect(img, x, y + h.saturating_sub(2), w, 2, color);
    fill_rect(img, x, y, 2, h, color);
    fill_rect(img, x + w.saturating_sub(2), y, 2, h, color);
}

fn draw_cursor(img: &mut RgbImage, cx: i32, cy: i32) {
    let color = Rgb([245, 158, 11]);
    for d in -10..=10 {
        put_safe(img, cx + d, cy, color);
        put_safe(img, cx, cy + d, color);
    }
    put_safe(img, cx, cy, Rgb([255, 255, 255]));
}

fn put_safe(img: &mut RgbImage, x: i32, y: i32, color: Rgb<u8>) {
    if x >= 0 && y >= 0 && (x as u32) < MOCK_WIDTH && (y as u32) < MOCK_HEIGHT {
        img.put_pixel(x as u32, y as u32, color);
    }
}

fn draw_text(img: &mut RgbImage, x: u32, y: u32, text: &str, scale: u32, color: Rgb<u8>) {
    let mut cur_x = x;
    for ch in text.chars() {
        let glyph = glyph_5x7(ch.to_ascii_uppercase());
        for (row, bits) in glyph.iter().enumerate() {
            for col in 0..5 {
                if (bits >> (4 - col)) & 1 == 1 {
                    fill_rect(
                        img,
                        cur_x + col * scale,
                        y + (row as u32) * scale,
                        scale,
                        scale,
                        color,
                    );
                }
            }
        }
        cur_x += 6 * scale;
    }
}

fn glyph_5x7(ch: char) -> [u8; 7] {
    match ch {
        'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        'C' => [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E],
        'D' => [0x1C, 0x12, 0x11, 0x11, 0x11, 0x12, 0x1C],
        'E' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F],
        'F' => [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x10],
        'G' => [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0F],
        'H' => [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        'I' => [0x0E, 0x04, 0x04, 0x04, 0x04, 0x04, 0x0E],
        'J' => [0x07, 0x02, 0x02, 0x02, 0x12, 0x12, 0x0C],
        'K' => [0x11, 0x12, 0x14, 0x18, 0x14, 0x12, 0x11],
        'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        'M' => [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11],
        'N' => [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11],
        'O' => [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'P' => [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10],
        'Q' => [0x0E, 0x11, 0x11, 0x11, 0x15, 0x12, 0x0D],
        'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        'S' => [0x0F, 0x10, 0x10, 0x0E, 0x01, 0x01, 0x1E],
        'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        'U' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E],
        'V' => [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 0x04],
        'W' => [0x11, 0x11, 0x11, 0x15, 0x15, 0x1B, 0x11],
        'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        '0' => [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E],
        '1' => [0x04, 0x0C, 0x04, 0x04, 0x04, 0x04, 0x0E],
        '2' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x08, 0x1F],
        '3' => [0x1F, 0x02, 0x04, 0x02, 0x01, 0x11, 0x0E],
        '4' => [0x02, 0x06, 0x0A, 0x12, 0x1F, 0x02, 0x02],
        '5' => [0x1F, 0x10, 0x1E, 0x01, 0x01, 0x11, 0x0E],
        '6' => [0x06, 0x08, 0x10, 0x1E, 0x11, 0x11, 0x0E],
        '7' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x08, 0x08],
        '8' => [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E],
        '9' => [0x0E, 0x11, 0x11, 0x0F, 0x01, 0x02, 0x0C],
        ':' => [0x00, 0x04, 0x04, 0x00, 0x04, 0x04, 0x00],
        '.' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x04, 0x04],
        '-' => [0x00, 0x00, 0x00, 0x1F, 0x00, 0x00, 0x00],
        '+' => [0x00, 0x04, 0x04, 0x1F, 0x04, 0x04, 0x00],
        '/' => [0x01, 0x02, 0x02, 0x04, 0x08, 0x08, 0x10],
        '[' => [0x0E, 0x08, 0x08, 0x08, 0x08, 0x08, 0x0E],
        ']' => [0x0E, 0x02, 0x02, 0x02, 0x02, 0x02, 0x0E],
        '(' => [0x02, 0x04, 0x08, 0x08, 0x08, 0x04, 0x02],
        ')' => [0x08, 0x04, 0x02, 0x02, 0x02, 0x04, 0x08],
        '&' => [0x0C, 0x12, 0x14, 0x08, 0x15, 0x12, 0x0D],
        '#' => [0x0A, 0x0A, 0x1F, 0x0A, 0x1F, 0x0A, 0x0A],
        '>' => [0x10, 0x08, 0x04, 0x02, 0x04, 0x08, 0x10],
        '?' => [0x0E, 0x11, 0x01, 0x02, 0x04, 0x00, 0x04],
        '|' => [0x04, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        '_' => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x1F],
        _ => [0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00],
    }
}

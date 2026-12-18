use crate::capture::MockScenario;
use crate::hid::HidActionRequest;
use crate::state::MockScreenState;

/// Applies a simulated HID action to MockScreenState.
/// If the target is frozen (`HmiFrozenOs`), `NoSignal`, or `BlackScreen`, state is NOT mutated
/// so frame-differencing accurately reports zero reaction.
pub fn apply_simulated_hid(state: &mut MockScreenState, req: &HidActionRequest) {
    if matches!(
        state.scenario,
        MockScenario::HmiFrozenOs | MockScenario::NoSignal | MockScenario::BlackScreen
    ) {
        return;
    }

    state.interaction_count += 1;

    if let (Some(x), Some(y)) = (req.x, req.y) {
        state.cursor_x = x.min(1000);
        state.cursor_y = y.min(1000);
    }

    let action = req.action.to_lowercase();
    match action.as_str() {
        "click" | "double_click" | "right_click" => {
            let x = state.cursor_x;
            let y = state.cursor_y;
            state.last_event = format!("CLICK ({},{})", x, y);
            handle_click_on_scenario(state, x, y);
        }
        "move" => {
            state.last_event = format!("MOVE ({},{})", state.cursor_x, state.cursor_y);
        }
        "type" => {
            if let Some(txt) = &req.text {
                state.typed_buffer.push_str(txt);
                if state.typed_buffer.len() > 48 {
                    let tail = state.typed_buffer.len() - 48;
                    state.typed_buffer.drain(..tail);
                }
                state.last_event = format!("TYPE \"{}\"", txt);
            }
        }
        "key_press" | "hotkey" => {
            if let Some(k) = &req.key {
                let upper = k.to_uppercase();
                state.last_event = format!("KEY {}", upper);
                handle_key_on_scenario(state, &upper);
            }
        }
        _ => {
            state.last_event = format!("ACTION {}", action);
        }
    }
}

fn handle_click_on_scenario(state: &mut MockScreenState, x: u16, y: u16) {
    match state.scenario {
        MockScenario::BiosMenu => {
            if (94..=154).contains(&y) {
                let tab = ((x.saturating_sub(25)) / 140) as usize;
                if tab < 4 {
                    state.bios_tab = tab;
                }
            }
            if (210..=600).contains(&y) {
                let row = ((y - 210) / 94) as usize;
                if row < 5 {
                    state.bios_row = row;
                    if row == 4 {
                        state.bios_modal_open = true;
                    }
                }
            }
            if state.bios_modal_open && (525..=595).contains(&y) {
                state.bios_modal_open = false;
            }
        }
        MockScenario::OsDesktop => {
            // Format Disk button around x: 390..578, y: 400..478
            if (390..=578).contains(&x) && (400..=478).contains(&y) {
                state.os_format_confirm = !state.os_format_confirm;
            } else {
                state.os_dialog_open = !state.os_dialog_open;
            }
        }
        MockScenario::HmiAlive => {
            if (500..=620).contains(&y) {
                if x < 340 {
                    state.hmi_pump_on = !state.hmi_pump_on;
                } else if x < 670 {
                    state.hmi_valve_open = !state.hmi_valve_open;
                } else {
                    state.hmi_alarm_active = !state.hmi_alarm_active;
                }
            }
        }
        _ => {}
    }
}

fn handle_key_on_scenario(state: &mut MockScreenState, key: &str) {
    if state.scenario == MockScenario::BiosMenu {
        match key {
            "DOWN" => state.bios_row = (state.bios_row + 1) % 5,
            "UP" => state.bios_row = if state.bios_row == 0 { 4 } else { state.bios_row - 1 },
            "LEFT" => state.bios_tab = if state.bios_tab == 0 { 3 } else { state.bios_tab - 1 },
            "RIGHT" | "TAB" => state.bios_tab = (state.bios_tab + 1) % 4,
            "F10" => state.bios_modal_open = true,
            "ESC" => state.bios_modal_open = false,
            "ENTER" => {
                if state.bios_row == 4 {
                    state.bios_modal_open = true;
                } else if state.bios_modal_open {
                    state.bios_modal_open = false;
                }
            }
            _ => {}
        }
    } else if state.scenario == MockScenario::HmiAlive && (key == "ENTER" || key == "TAB" || key == "ESC") {
        state.hmi_alarm_active = !state.hmi_alarm_active;
    } else if state.scenario == MockScenario::OsDesktop && key == "ESC" {
        state.os_format_confirm = false;
    }
}

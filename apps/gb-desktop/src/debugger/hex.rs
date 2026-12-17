use eframe::egui;

const HEX_RADIX: u32 = 16;
const HEX_PREFIXES: [&str; 3] = ["$", "0x", "0X"];
const GOTO_LABEL: &str = "Go to";
const GOTO_HINT: &str = "hex address";
const GOTO_WIDTH: f32 = 90.0;

fn parse_hex(text: &str) -> Option<u16> {
    let trimmed = text.trim();
    let digits = HEX_PREFIXES
        .iter()
        .find_map(|prefix| trimmed.strip_prefix(prefix))
        .unwrap_or(trimmed);
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(HEX_RADIX)) {
        return None;
    }
    u16::from_str_radix(digits, HEX_RADIX).ok()
}

pub(crate) fn goto_field(ui: &mut egui::Ui, text: &mut String) -> Option<u16> {
    ui.horizontal(|ui| {
        ui.label(GOTO_LABEL);
        let response = ui.add(
            egui::TextEdit::singleline(text)
                .hint_text(GOTO_HINT)
                .desired_width(GOTO_WIDTH),
        );
        let submitted = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
        if submitted { parse_hex(text) } else { None }
    })
    .inner
}

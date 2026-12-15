use eframe::egui::{self, Key};
use gb_core::Buttons;
use gilrs::{Axis, Button, Gilrs};

const STICK_DEADZONE: f32 = 0.5;

const KEY_BINDINGS: [(Key, Buttons); 8] = [
    (Key::ArrowRight, Buttons::RIGHT),
    (Key::ArrowLeft, Buttons::LEFT),
    (Key::ArrowUp, Buttons::UP),
    (Key::ArrowDown, Buttons::DOWN),
    (Key::X, Buttons::A),
    (Key::Z, Buttons::B),
    (Key::Enter, Buttons::START),
    (Key::Backspace, Buttons::SELECT),
];

const GAMEPAD_BINDINGS: [(Button, Buttons); 8] = [
    (Button::East, Buttons::A),
    (Button::South, Buttons::B),
    (Button::Start, Buttons::START),
    (Button::Select, Buttons::SELECT),
    (Button::DPadRight, Buttons::RIGHT),
    (Button::DPadLeft, Buttons::LEFT),
    (Button::DPadUp, Buttons::UP),
    (Button::DPadDown, Buttons::DOWN),
];

pub struct InputState {
    gilrs: Option<Gilrs>,
    last_sent: Option<Buttons>,
}

impl InputState {
    pub fn new() -> Self {
        let gilrs = Gilrs::new()
            .inspect_err(|err| eprintln!("gamepad initialization failed: {err}"))
            .ok();
        Self {
            gilrs,
            last_sent: None,
        }
    }

    pub fn reset(&mut self) {
        self.last_sent = None;
    }

    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Buttons> {
        let combined = read_keyboard(ctx) | self.read_gamepad();
        if self.last_sent == Some(combined) {
            return None;
        }
        self.last_sent = Some(combined);
        Some(combined)
    }

    fn read_gamepad(&mut self) -> Buttons {
        let Some(gilrs) = self.gilrs.as_mut() else {
            return Buttons::empty();
        };
        while gilrs.next_event().is_some() {}
        let mut buttons = Buttons::empty();
        for (_id, gamepad) in gilrs.gamepads() {
            if !gamepad.is_connected() {
                continue;
            }
            buttons |= pressed_buttons(&GAMEPAD_BINDINGS, |button| gamepad.is_pressed(button));
            buttons |= stick_direction(
                gamepad.value(Axis::LeftStickX),
                Buttons::RIGHT,
                Buttons::LEFT,
            );
            buttons |= stick_direction(gamepad.value(Axis::LeftStickY), Buttons::UP, Buttons::DOWN);
        }
        buttons
    }
}

fn read_keyboard(ctx: &egui::Context) -> Buttons {
    ctx.input(|input| pressed_buttons(&KEY_BINDINGS, |key| input.key_down(key)))
}

fn pressed_buttons<T: Copy>(bindings: &[(T, Buttons)], is_down: impl Fn(T) -> bool) -> Buttons {
    bindings
        .iter()
        .filter(|&&(control, _)| is_down(control))
        .fold(Buttons::empty(), |buttons, &(_, button)| buttons | button)
}

fn stick_direction(value: f32, positive: Buttons, negative: Buttons) -> Buttons {
    if value > STICK_DEADZONE {
        positive
    } else if value < -STICK_DEADZONE {
        negative
    } else {
        Buttons::empty()
    }
}

import { Button } from "./pkg/gb_web.js";

const STICK_DEADZONE = 0.5;
const GP_BUTTON_A = 1;
const GP_BUTTON_B = 0;
const GP_BUTTON_SELECT = 8;
const GP_BUTTON_START = 9;
const GP_DPAD_UP = 12;
const GP_DPAD_DOWN = 13;
const GP_DPAD_LEFT = 14;
const GP_DPAD_RIGHT = 15;
const AXIS_LEFT_X = 0;
const AXIS_LEFT_Y = 1;

const FORM_TAGS: ReadonlySet<string> = new Set(["INPUT", "SELECT", "TEXTAREA"]);
const BUTTON_ACTIVATION_KEYS: ReadonlySet<string> = new Set(["Enter", "Space"]);

function shouldIgnoreKeyEvent(event: KeyboardEvent): boolean {
  const target = event.target;
  if (!(target instanceof Element)) {
    return false;
  }
  if (FORM_TAGS.has(target.tagName)) {
    return true;
  }
  return target.tagName === "BUTTON" && BUTTON_ACTIVATION_KEYS.has(event.code);
}

const KEY_BINDINGS: ReadonlyMap<string, Button> = new Map([
  ["ArrowRight", Button.Right],
  ["ArrowLeft", Button.Left],
  ["ArrowUp", Button.Up],
  ["ArrowDown", Button.Down],
  ["KeyX", Button.A],
  ["KeyZ", Button.B],
  ["Enter", Button.Start],
  ["Backspace", Button.Select],
]);

const GAMEPAD_BINDINGS: ReadonlyArray<readonly [number, Button]> = [
  [GP_BUTTON_A, Button.A],
  [GP_BUTTON_B, Button.B],
  [GP_BUTTON_SELECT, Button.Select],
  [GP_BUTTON_START, Button.Start],
  [GP_DPAD_RIGHT, Button.Right],
  [GP_DPAD_LEFT, Button.Left],
  [GP_DPAD_UP, Button.Up],
  [GP_DPAD_DOWN, Button.Down],
];

const ALL_BUTTONS: ReadonlyArray<Button> = [
  Button.Right,
  Button.Left,
  Button.Up,
  Button.Down,
  Button.A,
  Button.B,
  Button.Select,
  Button.Start,
];

type SetButton = (button: Button, pressed: boolean) => void;

export class InputController {
  private readonly keyPressed = new Set<Button>();
  private readonly latched = new Set<Button>();
  private readonly sent = new Map<Button, boolean>();
  private gamepadAllowed = true;

  constructor() {
    window.addEventListener("keydown", this.onKeyDown);
    window.addEventListener("keyup", this.onKeyUp);
    window.addEventListener("blur", this.onBlur);
  }

  poll(setButton: SetButton): void {
    const gamepadPressed = this.readGamepad();
    for (const button of gamepadPressed) {
      this.latched.add(button);
    }
    for (const button of ALL_BUTTONS) {
      const pressed =
        this.keyPressed.has(button) || this.latched.has(button) || gamepadPressed.has(button);
      if (this.sent.get(button) !== pressed) {
        this.sent.set(button, pressed);
        setButton(button, pressed);
      }
    }
  }

  frameEmulated(): void {
    this.latched.clear();
  }

  resync(): void {
    this.sent.clear();
    this.latched.clear();
  }

  releaseAll(setButton: SetButton): void {
    this.keyPressed.clear();
    this.latched.clear();
    for (const button of ALL_BUTTONS) {
      if (this.sent.get(button)) {
        this.sent.set(button, false);
        setButton(button, false);
      }
    }
  }

  private readonly onKeyDown = (event: KeyboardEvent): void => {
    if (shouldIgnoreKeyEvent(event)) {
      return;
    }
    const button = KEY_BINDINGS.get(event.code);
    if (button === undefined) {
      return;
    }
    event.preventDefault();
    this.keyPressed.add(button);
    this.latched.add(button);
  };

  private readonly onKeyUp = (event: KeyboardEvent): void => {
    const button = KEY_BINDINGS.get(event.code);
    if (button === undefined) {
      return;
    }
    if (this.keyPressed.has(button)) {
      event.preventDefault();
      this.keyPressed.delete(button);
    }
  };

  private readonly onBlur = (): void => {
    this.keyPressed.clear();
  };

  private readGamepad(): Set<Button> {
    const pressed = new Set<Button>();
    if (!this.gamepadAllowed) {
      return pressed;
    }
    let gamepads: (Gamepad | null)[];
    try {
      gamepads = navigator.getGamepads();
    } catch {
      this.gamepadAllowed = false;
      return pressed;
    }
    for (const gp of gamepads) {
      if (!gp || !gp.connected) {
        continue;
      }
      for (const [index, button] of GAMEPAD_BINDINGS) {
        if (gp.buttons[index]?.pressed) {
          pressed.add(button);
        }
      }
      const axisX = gp.axes[AXIS_LEFT_X] ?? 0;
      const axisY = gp.axes[AXIS_LEFT_Y] ?? 0;
      if (axisX > STICK_DEADZONE) {
        pressed.add(Button.Right);
      } else if (axisX < -STICK_DEADZONE) {
        pressed.add(Button.Left);
      }
      if (axisY > STICK_DEADZONE) {
        pressed.add(Button.Down);
      } else if (axisY < -STICK_DEADZONE) {
        pressed.add(Button.Up);
      }
    }
    return pressed;
  }
}

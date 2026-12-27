use std::time::Instant;

use glam::Vec2;
use glfw::{Action, Glfw, JoystickId};

use super::buttons::Buttons;
use super::vibration::{Motors, Shake};

const BUTTON_COUNT: usize = 15;
const AXIS_COUNT: usize = 6;
const MAX_PLAYERS: usize = 4;
/// A trigger that nobody touches is not always exactly 0.
const TRIGGER_DEAD_ZONE: f32 = 0.05;
/// How GLFW starts the id of a gamepad that Windows can shake. It is "xinput".
const XINPUT_ID: &str = "78696e707574";

const JOYSTICKS: [JoystickId; 16] = [
    JoystickId::Joystick1,
    JoystickId::Joystick2,
    JoystickId::Joystick3,
    JoystickId::Joystick4,
    JoystickId::Joystick5,
    JoystickId::Joystick6,
    JoystickId::Joystick7,
    JoystickId::Joystick8,
    JoystickId::Joystick9,
    JoystickId::Joystick10,
    JoystickId::Joystick11,
    JoystickId::Joystick12,
    JoystickId::Joystick13,
    JoystickId::Joystick14,
    JoystickId::Joystick15,
    JoystickId::Joystick16,
];

macro_rules! gamepad_buttons {
    ($($name:ident),+ $(,)?) => {
        /// The names of an Xbox gamepad, in the order of GLFW. On a PlayStation gamepad
        /// `A` is the cross, `B` the circle, `X` the square and `Y` the triangle.
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum GamepadButton { $($name),+ }

        impl GamepadButton {
            pub const ALL: [Self; BUTTON_COUNT] = [$(Self::$name),+];

            /// `left bumper` is the same as `LeftBumper`.
            pub fn find(name: &str) -> Option<Self> {
                let name = name.replace([' ', '_'], "");
                Self::ALL.into_iter().find(|button| button.name().eq_ignore_ascii_case(&name))
            }

            pub fn name(self) -> &'static str {
                match self { $(Self::$name => stringify!($name)),+ }
            }
        }
    };
}

gamepad_buttons!(
    A,
    B,
    X,
    Y,
    LeftBumper,
    RightBumper,
    Back,
    Start,
    Guide,
    LeftStick,
    RightStick,
    DpadUp,
    DpadRight,
    DpadDown,
    DpadLeft,
);

/// What the driver says. The axes go from -1 to 1: left x and y, right x and y, triggers.
#[derive(Clone, Copy)]
pub(crate) struct GamepadState {
    pub buttons: [bool; BUTTON_COUNT],
    pub axes: [f32; AXIS_COUNT],
}

impl From<glfw::GamepadState> for GamepadState {
    fn from(state: glfw::GamepadState) -> Self {
        use glfw::GamepadAxis::*;
        use glfw::GamepadButton::*;
        let buttons = [
            ButtonA,
            ButtonB,
            ButtonX,
            ButtonY,
            ButtonLeftBumper,
            ButtonRightBumper,
            ButtonBack,
            ButtonStart,
            ButtonGuide,
            ButtonLeftThumb,
            ButtonRightThumb,
            ButtonDpadUp,
            ButtonDpadRight,
            ButtonDpadDown,
            ButtonDpadLeft,
        ];
        let axes =
            [AxisLeftX, AxisLeftY, AxisRightX, AxisRightY, AxisLeftTrigger, AxisRightTrigger];
        Self {
            buttons: buttons.map(|button| state.get_button_state(button) != Action::Release),
            axes: axes.map(|axis| state.get_axis(axis)),
        }
    }
}

/// One gamepad. When it is not connected, nothing on it is down.
#[derive(Default)]
pub struct Gamepad {
    joystick: Option<JoystickId>,
    connected: bool,
    name: String,
    buttons: Buttons<BUTTON_COUNT>,
    left_stick: Vec2,
    right_stick: Vec2,
    left_trigger: f32,
    right_trigger: f32,
    /// Its number in Windows, when it can shake.
    motor: Option<u32>,
    shake: Shake,
    /// What the motors do now.
    sent: Vec2,
}

/// A stick never goes back to exactly 0, so its middle is cut out.
fn stick(x: f32, y: f32, dead_zone: f32) -> Vec2 {
    // GLFW has -1 at the top
    let stick = Vec2::new(x, -y);
    let length = stick.length();
    let dead_zone = dead_zone.clamp(0.0, 0.9);
    if !length.is_finite() || length <= dead_zone {
        return Vec2::ZERO;
    }
    stick / length * ((length - dead_zone) / (1.0 - dead_zone)).min(1.0)
}

fn trigger(axis: f32) -> f32 {
    let value = (axis + 1.0) / 2.0;
    if value > TRIGGER_DEAD_ZONE { value.min(1.0) } else { 0.0 }
}

impl Gamepad {
    fn set(&mut self, state: &GamepadState, dead_zone: f32) {
        for (index, down) in state.buttons.iter().enumerate() {
            self.buttons.set(index as i32, *down);
        }
        let [left_x, left_y, right_x, right_y, left, right] = state.axes;
        self.left_stick = stick(left_x, left_y, dead_zone);
        self.right_stick = stick(right_x, right_y, dead_zone);
        (self.left_trigger, self.right_trigger) = (trigger(left), trigger(right));
    }

    fn release_all(&mut self) {
        self.buttons.release_all();
        (self.left_stick, self.right_stick) = (Vec2::ZERO, Vec2::ZERO);
        (self.left_trigger, self.right_trigger) = (0.0, 0.0);
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    /// Such as `Xbox Controller`, empty when it is not connected.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// PlayStation gamepads only can when a program such as Steam shows them as Xbox ones.
    pub fn can_vibrate(&self) -> bool {
        self.motor.is_some()
    }

    pub fn is_button_down(&self, button: GamepadButton) -> bool {
        self.buttons.is_down(button as usize)
    }

    pub fn is_button_pressed(&self, button: GamepadButton) -> bool {
        self.buttons.is_pressed(button as usize)
    }

    pub fn is_button_released(&self, button: GamepadButton) -> bool {
        self.buttons.is_released(button as usize)
    }

    /// x is 1 at the right and y is 1 at the top. It is never longer than 1.
    pub fn left_stick(&self) -> Vec2 {
        self.left_stick
    }

    pub fn right_stick(&self) -> Vec2 {
        self.right_stick
    }

    /// From 0 to 1.
    pub fn left_trigger(&self) -> f32 {
        self.left_trigger
    }

    pub fn right_trigger(&self) -> f32 {
        self.right_trigger
    }
}

/// The gamepads of up to four players. A player keeps the number until the gamepad is unplugged.
pub struct Gamepads {
    /// How far a stick must move until it counts, from 0 to 0.9.
    pub dead_zone: f32,
    /// How strong every vibration is, from 0 to 1, for the options of a game.
    pub vibration: f32,
    pads: [Gamepad; MAX_PLAYERS],
    /// Loaded with the first gamepad.
    motors: Option<Motors>,
}

impl Default for Gamepads {
    fn default() -> Self {
        Self { dead_zone: 0.15, vibration: 1.0, pads: Default::default(), motors: None }
    }
}

impl Gamepads {
    /// The first player is 1. Panics when it is not from 1 to 4.
    pub fn player(&self, number: usize) -> &Gamepad {
        self.find(number).expect("the players are 1 to 4")
    }

    pub(crate) fn find(&self, number: usize) -> Option<&Gamepad> {
        self.pads.get(number.wrapping_sub(1))
    }

    /// How many are connected.
    pub fn count(&self) -> usize {
        self.pads.iter().filter(|pad| pad.connected).count()
    }

    /// Shakes the gamepad of a player for some seconds. `strong` is the slow, heavy motor and
    /// `weak` the fast, light one, from 0 to 1. A new one replaces the last one.
    /// Nothing happens without a gamepad that can.
    pub fn vibrate(&mut self, number: usize, strong: f32, weak: f32, seconds: f32) {
        if let Some(pad) = self.pads.get_mut(number.wrapping_sub(1)) {
            pad.shake = Shake::new(Vec2::new(strong, weak), seconds);
        }
    }

    pub fn stop_vibration(&mut self, number: usize) {
        self.vibrate(number, 0.0, 0.0, 0.0);
    }

    /// The game ends, so nothing goes on.
    pub fn stop_all_vibrations(&mut self) {
        for number in 1..=MAX_PLAYERS {
            self.stop_vibration(number);
        }
        self.send_shakes(true);
    }

    /// Only changes go to Windows.
    fn send_shakes(&mut self, is_focused: bool) {
        let now = Instant::now();
        let volume = if is_focused { self.vibration.clamp(0.0, 1.0) } else { 0.0 };
        for pad in &mut self.pads {
            let strength = pad.shake.strength(now) * volume;
            let changed = strength != std::mem::replace(&mut pad.sent, strength);
            if let (true, Some(motors), Some(motor)) = (changed, &self.motors, pad.motor) {
                motors.set(motor, strength);
            }
        }
    }

    /// Called at the end of the frame, before the new state is read.
    pub(crate) fn update(&mut self) {
        for pad in &mut self.pads {
            pad.buttons.update();
        }
    }

    pub(crate) fn read(&mut self, glfw: &Glfw, is_focused: bool) {
        for pad in &mut self.pads {
            if pad.joystick.is_some_and(|id| !glfw.get_joystick(id).is_gamepad()) {
                report!(Info, "[Gamepad] {} is gone", pad.name);
                pad.release_all();
                (pad.joystick, pad.connected, pad.motor) = (None, false, None);
                (pad.shake, pad.sent) = Default::default();
                pad.name.clear();
            }
        }
        for id in JOYSTICKS {
            if self.pads.iter().any(|pad| pad.joystick == Some(id)) {
                continue;
            }
            let joystick = glfw.get_joystick(id);
            if !joystick.is_gamepad() {
                continue;
            }
            let used: Vec<_> = self.pads.iter().filter_map(|pad| pad.motor).collect();
            let free = self.pads.iter_mut().enumerate().find(|(_, pad)| pad.joystick.is_none());
            let Some((index, pad)) = free else { break };
            (pad.joystick, pad.connected) = (Some(id), true);
            pad.name = joystick.get_gamepad_name().unwrap_or_default();
            if joystick.get_guid().is_some_and(|id| id.starts_with(XINPUT_ID)) {
                // GLFW finds them in the order of Windows
                pad.motor = self.motors.get_or_insert_with(Motors::load).find(&used);
            }
            report!(Info, "[Gamepad] {} is player {}", pad.name, index + 1);
        }
        for pad in &mut self.pads {
            let Some(id) = pad.joystick else { continue };
            // the buttons are for another program
            let state = is_focused.then(|| glfw.get_joystick(id).get_gamepad_state()).flatten();
            match state {
                Some(state) => pad.set(&GamepadState::from(state), self.dead_zone),
                None => pad.release_all(),
            }
        }
        self.send_shakes(is_focused);
    }

    /// What the motors of a player do now.
    #[cfg(test)]
    pub(crate) fn sent_for_tests(&mut self, number: usize) -> Vec2 {
        self.send_shakes(true);
        self.pads[number - 1].sent
    }

    #[cfg(test)]
    pub(crate) fn set_for_tests(&mut self, number: usize, state: &GamepadState) {
        let pad = &mut self.pads[number - 1];
        pad.connected = true;
        pad.name = "Test Pad".to_string();
        pad.set(state, self.dead_zone);
    }
}

impl Drop for Gamepads {
    fn drop(&mut self) {
        self.stop_all_vibrations();
    }
}

#[cfg(test)]
impl GamepadState {
    /// Nothing is touched.
    pub(crate) const REST: Self =
        Self { buttons: [false; BUTTON_COUNT], axes: [0.0, 0.0, 0.0, 0.0, -1.0, -1.0] };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sticks_have_a_dead_zone_and_triggers_start_at_zero() {
        let mut pads = Gamepads::default();
        assert!(!pads.player(1).is_connected() && pads.count() == 0);
        let mut state = GamepadState::REST;
        state.axes[0] = 0.1;
        state.axes[3] = -1.0;
        state.axes[5] = 0.0;
        pads.set_for_tests(1, &state);
        let pad = pads.player(1);
        assert_eq!((pad.left_stick(), pad.right_stick()), (Vec2::ZERO, Vec2::Y));
        assert_eq!((pad.left_trigger(), pad.right_trigger()), (0.0, 0.5));
        // the corner of a square stick is not faster
        state.axes[..2].copy_from_slice(&[1.0, 1.0]);
        pads.set_for_tests(1, &state);
        assert!((pads.player(1).left_stick().length() - 1.0).abs() < 1e-5);
        assert!(pads.player(1).left_stick().y < 0.0);
    }

    #[test]
    fn gamepads_shake_only_for_the_game() {
        let mut pads = Gamepads::default();
        pads.vibrate(1, 1.0, 0.5, 60.0);
        // there is no such player
        pads.vibrate(0, 1.0, 1.0, 60.0);
        assert_eq!(pads.sent_for_tests(1), Vec2::new(1.0, 0.5));
        assert_eq!(pads.sent_for_tests(2), Vec2::ZERO);
        pads.vibration = 0.5;
        assert_eq!(pads.sent_for_tests(1), Vec2::new(0.5, 0.25));
        pads.send_shakes(false);
        assert_eq!(pads.pads[0].sent, Vec2::ZERO);
        assert_eq!(pads.sent_for_tests(1), Vec2::new(0.5, 0.25));
        pads.stop_all_vibrations();
        assert_eq!(pads.sent_for_tests(1), Vec2::ZERO);
        pads.vibrate(1, 1.0, 1.0, 0.0);
        assert_eq!(pads.sent_for_tests(1), Vec2::ZERO);
    }

    #[test]
    fn buttons_are_pressed_for_one_frame() {
        let mut pads = Gamepads::default();
        let mut state = GamepadState::REST;
        state.buttons[GamepadButton::Start as usize] = true;
        pads.set_for_tests(2, &state);
        assert!(pads.player(2).is_button_pressed(GamepadButton::Start));
        assert!(!pads.player(1).is_button_down(GamepadButton::Start));
        pads.update();
        pads.set_for_tests(2, &state);
        let pad = pads.player(2);
        assert!(pad.is_button_down(GamepadButton::Start));
        assert!(!pad.is_button_pressed(GamepadButton::Start));
        pads.update();
        pads.set_for_tests(2, &GamepadState::REST);
        assert!(pads.player(2).is_button_released(GamepadButton::Start));
        assert!(pads.find(0).is_none() && pads.find(5).is_none());
    }
}

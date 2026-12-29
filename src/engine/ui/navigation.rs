use glam::Vec2;

use super::components::Rect;
use crate::EngineContext;
use crate::core::KeyCode;
use crate::ecs::EngineObject;
use crate::input::{Gamepad, GamepadButton};

const MAX_PLAYERS: usize = 4;
/// How far a stick must go, so that a light touch moves nothing.
const STICK: f32 = 0.5;
/// How long a direction is held until it goes on by itself, and then the time of each step.
const FIRST_WAIT: f32 = 0.4;
const NEXT_WAIT: f32 = 0.12;
/// A button that is not in the same row is that much farther away.
const SIDE: f32 = 3.0;

/// y goes down, as on the screen.
const LEFT: Vec2 = Vec2::NEG_X;
const RIGHT: Vec2 = Vec2::X;
const UP: Vec2 = Vec2::NEG_Y;
const DOWN: Vec2 = Vec2::Y;

/// What the arrow keys, Enter and the gamepads want from the buttons in this frame.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Wish {
    pub step: Option<Vec2>,
    /// Enter or `A` went down.
    pub clicks: bool,
    /// It is still down.
    pub holds: bool,
}

/// Turns a direction that is held into steps.
#[derive(Default)]
pub(super) struct Navigation {
    direction: Option<Vec2>,
    wait: f32,
}

fn pads(ctx: &EngineContext) -> impl Iterator<Item = &Gamepad> {
    (1..=MAX_PLAYERS).map(|player| ctx.gamepads.player(player))
}

fn direction(ctx: &EngineContext) -> Option<Vec2> {
    let keys = [
        (KeyCode::Left, GamepadButton::DpadLeft, LEFT),
        (KeyCode::Right, GamepadButton::DpadRight, RIGHT),
        (KeyCode::Up, GamepadButton::DpadUp, UP),
        (KeyCode::Down, GamepadButton::DpadDown, DOWN),
    ];
    let is_down = |(key, button, _): &&(KeyCode, GamepadButton, Vec2)| {
        ctx.input.is_key_down(*key) || pads(ctx).any(|pad| pad.is_button_down(*button))
    };
    if let Some((.., direction)) = keys.iter().find(is_down) {
        return Some(*direction);
    }
    let stick =
        pads(ctx).map(Gamepad::left_stick).find(|stick| stick.abs().max_element() > STICK)?;
    Some(match stick.x.abs() > stick.y.abs() {
        true if stick.x < 0.0 => LEFT,
        true => RIGHT,
        false if stick.y > 0.0 => UP,
        false => DOWN,
    })
}

impl Navigation {
    pub fn read(&mut self, ctx: &EngineContext) -> Wish {
        let direction = direction(ctx);
        let is_new = direction != self.direction;
        self.direction = direction;
        self.wait = if is_new { FIRST_WAIT } else { self.wait - ctx.time.real_delta() };
        let repeats = self.wait <= 0.0;
        if repeats {
            self.wait = NEXT_WAIT;
        }
        let keys = [KeyCode::Enter, KeyCode::KeypadEnter];
        let a = GamepadButton::A;
        Wish {
            step: direction.filter(|_| is_new || repeats),
            clicks: keys.iter().any(|key| ctx.input.is_key_pressed(*key))
                || pads(ctx).any(|pad| pad.is_button_pressed(a)),
            holds: keys.iter().any(|key| ctx.input.is_key_down(*key))
                || pads(ctx).any(|pad| pad.is_button_down(a)),
        }
    }
}

fn center(rect: Rect) -> Vec2 {
    (rect.min + rect.max) / 2.0
}

/// The highest one, and of these the one at the left.
pub(super) fn first(buttons: &[(EngineObject, Rect)]) -> Option<EngineObject> {
    let order = |rect: Rect| (center(rect).y, center(rect).x);
    let first = buttons.iter().min_by(|(_, a), (_, b)| {
        let ((ay, ax), (by, bx)) = (order(*a), order(*b));
        ay.total_cmp(&by).then(ax.total_cmp(&bx))
    });
    first.map(|(object, _)| *object)
}

/// The closest button in a direction. After the last one of a row it is the first one again.
pub(super) fn next(
    buttons: &[(EngineObject, Rect)],
    from: (EngineObject, Rect),
    direction: Vec2,
) -> Option<EngineObject> {
    let (object, start) = from;
    let half = (start.size() / 2.0).dot(direction.abs());
    let side = direction.perp().abs();
    let others = buttons.iter().filter(|(other, _)| *other != object).map(|(other, rect)| {
        let way = center(*rect) - center(start);
        // the space between them across the direction, 0 when they are in one row
        let space = (rect.min - start.max).max(start.min - rect.max).dot(side).max(0.0);
        (*other, way.dot(direction), space, way.dot(side).abs())
    });
    let others: Vec<_> = others.collect();
    let ahead = others.iter().filter(|(_, along, ..)| *along > half);
    let far = |(_, along, space, across): &(EngineObject, f32, f32, f32)| {
        along + space * SIDE + across * 0.1
    };
    let closest = ahead.min_by(|a, b| far(a).total_cmp(&far(b)));
    let behind = others.iter().filter(|(_, along, space, _)| *along < -half && *space == 0.0);
    let found = closest.or_else(|| behind.min_by(|a, b| a.1.total_cmp(&b.1)));
    found.map(|(object, ..)| *object)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ecs::Scene;
    use crate::input::GamepadState;

    fn buttons<const N: usize>(places: [(f32, f32); N]) -> [(EngineObject, Rect); N] {
        let mut scene = Scene::for_tests();
        places.map(|(x, y)| {
            let min = Vec2::new(x, y);
            let rect = Rect { min, max: min + Vec2::new(100.0, 40.0) };
            (scene.create_engine_object(&format!("button {x} {y}")), rect)
        })
    }

    #[test]
    fn it_goes_through_rows_and_columns() {
        // two rows of two, and a wide gap to one below
        let all = buttons([(0.0, 0.0), (120.0, 0.0), (0.0, 50.0), (120.0, 50.0), (60.0, 300.0)]);
        let go = |from: usize, direction| {
            let found = next(&all, all[from], direction);
            found.map(|object| all.iter().position(|(other, _)| *other == object).unwrap())
        };
        assert_eq!(first(&all), Some(all[0].0));
        assert_eq!((go(0, RIGHT), go(0, DOWN)), (Some(1), Some(2)));
        assert_eq!((go(3, LEFT), go(3, UP), go(3, DOWN)), (Some(2), Some(1), Some(4)));
        // around the end
        assert_eq!((go(1, RIGHT), go(0, UP)), (Some(0), Some(4)));
        assert_eq!(next(&all[..1], all[0], DOWN), None);
        assert_eq!(first(&[]), None);
    }

    #[test]
    fn a_column_that_is_not_straight_has_no_sides() {
        let all = buttons([(0.0, 0.0), (10.0, 50.0), (0.0, 100.0)]);
        assert_eq!(next(&all, all[0], RIGHT), None);
        assert_eq!(next(&all, all[0], DOWN), Some(all[1].0));
    }

    #[test]
    fn a_held_direction_repeats() {
        let mut ctx = EngineContext::for_tests();
        ctx.time.advance(0.11);
        let mut navigation = Navigation::default();
        assert_eq!(navigation.read(&ctx), Wish::default());
        let mut state = GamepadState::REST;
        (state.axes[0], state.axes[1]) = (0.2, 0.9);
        state.buttons[GamepadButton::A as usize] = true;
        // every player can use the menu
        ctx.gamepads.set_for_tests(2, &state);
        let wish = navigation.read(&ctx);
        assert_eq!(wish, Wish { step: Some(DOWN), clicks: true, holds: true });
        ctx.gamepads.update();
        ctx.gamepads.set_for_tests(2, &state);
        let steps: Vec<_> = (0..8).map(|_| navigation.read(&ctx).step.is_some()).collect();
        assert_eq!(steps.iter().position(|step| *step), Some(3));
        assert!(steps[4..].contains(&true) && !navigation.read(&ctx).clicks);
        ctx.gamepads.set_for_tests(2, &GamepadState::REST);
        assert_eq!(navigation.read(&ctx), Wish::default());
    }
}

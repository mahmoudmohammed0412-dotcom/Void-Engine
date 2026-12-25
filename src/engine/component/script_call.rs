use std::cell::{Cell, RefCell};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::Once;

use super::{Behaviour, ScriptContext};
use crate::ecs::EngineObject;
use crate::log::Place;

/// What a script is asked to do.
#[derive(Clone, Copy, Debug)]
pub enum ScriptCall {
    Start,
    Update,
    CollisionEnter(EngineObject),
    CollisionExit(EngineObject),
    TriggerEnter(EngineObject),
    TriggerExit(EngineObject),
    Click,
}

impl ScriptCall {
    /// The second object of a collision.
    pub fn other(self) -> Option<EngineObject> {
        match self {
            Self::CollisionEnter(other)
            | Self::CollisionExit(other)
            | Self::TriggerEnter(other)
            | Self::TriggerExit(other) => Some(other),
            Self::Start | Self::Update | Self::Click => None,
        }
    }
}

/// Why a script stopped.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScriptPanic {
    pub text: String,
    pub place: Option<Place>,
}

thread_local! {
    static LAST: RefCell<Option<ScriptPanic>> = const { RefCell::new(None) };
    static IN_SCRIPT: Cell<bool> = const { Cell::new(false) };
}

/// Remembers where a script panicked. The caller of `guard` writes the message.
fn remember_panics() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let before = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if !IN_SCRIPT.get() {
                return before(info);
            }
            let text = info.payload_as_str().unwrap_or("the script panicked").to_string();
            let place = info.location().map(|place| Place {
                file: place.file().to_string(),
                line: place.line(),
                column: place.column(),
            });
            LAST.set(Some(ScriptPanic { text, place }));
        }));
    });
}

/// Runs code of a script. A panic ends the script, not the program.
///
/// It is generic on purpose: then it is compiled into the library of the script. A panic
/// can only be caught inside the library where it started.
pub fn guard<R>(run: impl FnOnce() -> R) -> Result<R, ScriptPanic> {
    remember_panics();
    let outer = IN_SCRIPT.replace(true);
    let result = catch_unwind(AssertUnwindSafe(run));
    IN_SCRIPT.set(outer);
    result.map_err(|_| {
        let unknown = || ScriptPanic { text: "the script panicked".into(), place: None };
        LAST.take().unwrap_or_else(unknown)
    })
}

/// `#[derive(Behaviour)]` uses it.
pub fn run_script<T: Behaviour>(
    script: &mut T,
    ctx: &mut ScriptContext,
    call: ScriptCall,
) -> Result<(), ScriptPanic> {
    guard(|| match call {
        ScriptCall::Start => script.start(ctx),
        ScriptCall::Update => script.update(ctx),
        ScriptCall::CollisionEnter(other) => script.on_collision_enter(ctx, other),
        ScriptCall::CollisionExit(other) => script.on_collision_exit(ctx, other),
        ScriptCall::TriggerEnter(other) => script.on_trigger_enter(ctx, other),
        ScriptCall::TriggerExit(other) => script.on_trigger_exit(ctx, other),
        ScriptCall::Click => script.on_click(ctx),
    })
}

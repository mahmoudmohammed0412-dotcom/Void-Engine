use std::cell::{Cell, RefCell};
use std::ptr::NonNull;
use std::time::{Duration, Instant};

use mlua::{Error, Result};

use crate::component::ScriptContext;
use crate::ecs::EngineObject;
use crate::scripting::Later;

/// A script that runs longer in one call is probably in an endless loop.
const LIMIT: Duration = Duration::from_secs(3);

type Pointer = Option<NonNull<ScriptContext<'static>>>;

/// Gives the functions of the API the scene, but only while a script is called.
#[derive(Default)]
pub(super) struct Access {
    ctx: Cell<Pointer>,
    until: Cell<Option<Instant>>,
    pub running: Cell<Option<EngineObject>>,
    pub later: RefCell<Vec<Later>>,
}

/// Puts the old pointer back, also after a panic.
pub(super) struct Restore<'a> {
    cell: &'a Cell<Pointer>,
    old: Pointer,
}

impl Drop for Restore<'_> {
    fn drop(&mut self) {
        self.cell.set(self.old);
    }
}

impl Access {
    /// Scripts can use the scene until the result is dropped.
    pub fn open<'a>(&'a self, ctx: &'a mut ScriptContext<'_>) -> Restore<'a> {
        self.start_clock();
        let old = self.ctx.replace(Some(NonNull::from(ctx).cast()));
        Restore { cell: &self.ctx, old }
    }

    /// Scripts can not use the scene until the result is dropped.
    pub fn close(&self) -> Restore<'_> {
        self.start_clock();
        Restore { cell: &self.ctx, old: self.ctx.take() }
    }

    fn start_clock(&self) {
        self.until.set(Some(Instant::now() + LIMIT));
    }

    pub fn check_clock(&self) -> Result<()> {
        if self.until.get().is_some_and(|until| Instant::now() > until) {
            let text = "it did not finish in 3 seconds, is there an endless loop?";
            return Err(Error::runtime(text));
        }
        Ok(())
    }

    /// `run` must not call Lua.
    pub fn with<R>(&self, run: impl FnOnce(&mut ScriptContext) -> R) -> Result<R> {
        let Some(mut ctx) = self.ctx.get() else {
            let text = "the scene can only be used inside a function, such as start()";
            return Err(Error::runtime(text));
        };
        // a second call in `run` gets the error above, never the same scene twice
        let _closed = Restore { cell: &self.ctx, old: self.ctx.take() };
        // SAFETY: `open` borrows the context for as long as the pointer is in the cell, and
        // the pointer is out of the cell while this reference lives.
        Ok(run(unsafe { ctx.as_mut() }))
    }
}

use std::any::TypeId;
use std::time::Instant;

use super::SystemBase;
use crate::EngineContext;
use crate::component::{Component, ScriptCall, ScriptContext, ScriptPanic};
use crate::ecs::Scene;
use crate::ecs::manager::{ComponentEvent, ComponentListener, EngineObject};
use crate::log::{self, Level};
use crate::physics::Collision;
use crate::profiler::Section;
use crate::scripting::FileScripts;

struct Entry {
    object: EngineObject,
    type_id: TypeId,
    started: bool,
}

/// Runs the scripts, in the order they were added.
#[derive(Default)]
pub struct BehaviourSystem {
    behaviours: Vec<Entry>,
    /// The objects that lost their script files since the last frame.
    removed: Vec<EngineObject>,
}

impl BehaviourSystem {
    fn run(&mut self, scene: &mut Scene, engine: &mut EngineContext, update: bool) {
        for entry in &mut self.behaviours {
            let &mut Entry { object, type_id, started } = entry;
            let active = scene.is_active(object) && scene.components().is_active(object, type_id);
            if !active || (started && !update) {
                continue;
            }
            // the script leaves the store while it runs, so it can use the whole scene
            let Some(mut component) = scene.components_mut().take(object, type_id) else {
                continue;
            };
            let begin = Instant::now();
            let mut ctx = ScriptContext { object, scene, engine };
            let mut result = Ok(());
            if !started {
                entry.started = true;
                result = component.run_script(&mut ctx, ScriptCall::Start);
            }
            // `start` may have destroyed its own object
            if result.is_ok() && update && ctx.scene.contains(object) {
                result = component.run_script(&mut ctx, ScriptCall::Update);
            }
            // the script files have their own names there
            if type_id != TypeId::of::<FileScripts>() {
                engine.profiler.add_script(component.name().to_string(), begin);
            }
            finish(scene, object, type_id, component, result);
        }
    }
}

/// Puts the script back. One that panicked is switched off.
fn finish(
    scene: &mut Scene,
    object: EngineObject,
    type_id: TypeId,
    component: Box<dyn Component>,
    result: Result<(), ScriptPanic>,
) {
    if let Err(panic) = result {
        let text =
            format!("{} of {} stopped: {}", component.name(), scene.name(object), panic.text);
        log::write(Level::Error, text, panic.place);
        scene.components_mut().set_active(object, type_id, false);
    }
    scene.components_mut().put_back(object, type_id, component);
}

/// Calls the running scripts of one object.
fn tell(
    behaviours: &[Entry],
    scene: &mut Scene,
    engine: &mut EngineContext,
    object: EngineObject,
    call: ScriptCall,
) {
    for entry in behaviours.iter().filter(|entry| entry.object == object && entry.started) {
        let type_id = entry.type_id;
        // the script before this one may have destroyed the object
        if !scene.contains(object)
            || call.other().is_some_and(|other| !scene.contains(other))
            || !scene.is_active(object)
            || !scene.components().is_active(object, type_id)
        {
            continue;
        }
        let Some(mut component) = scene.components_mut().take(object, type_id) else {
            continue;
        };
        let result = component.run_script(&mut ScriptContext { object, scene, engine }, call);
        finish(scene, object, type_id, component, result);
    }
}

/// Tells the scripts what physics found in the last frame.
fn tell_collisions(behaviours: &[Entry], scene: &mut Scene, engine: &mut EngineContext) {
    let mut collisions = scene.physics.take_collisions();
    collisions.extend(scene.physics_2d.take_collisions());
    for collision in collisions {
        let Collision { object, other, started, is_trigger } = collision;
        let call = match (is_trigger, started) {
            (false, true) => ScriptCall::CollisionEnter(other),
            (false, false) => ScriptCall::CollisionExit(other),
            (true, true) => ScriptCall::TriggerEnter(other),
            (true, false) => ScriptCall::TriggerExit(other),
        };
        tell(behaviours, scene, engine, object, call);
    }
}

impl SystemBase for BehaviourSystem {
    fn start(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        self.run(scene, ctx, false);
    }

    /// Also starts the scripts that were added after the scene started.
    fn update(&mut self, scene: &mut Scene, ctx: &mut EngineContext) {
        let clicks = scene.take_clicks();
        for object in self.removed.drain(..) {
            ctx.scripts.forget(object);
        }
        if !scene.is_playing() {
            self.behaviours.iter_mut().for_each(|entry| entry.started = false);
            ctx.scripts.clear();
            return;
        }
        let started = Instant::now();
        tell_collisions(&self.behaviours, scene, ctx);
        for object in clicks {
            tell(&self.behaviours, scene, ctx, object, ScriptCall::Click);
        }
        self.run(scene, ctx, true);
        ctx.profiler.add(Section::Scripts, started);
    }
}

impl ComponentListener for BehaviourSystem {
    fn on_component_added(&mut self, event: ComponentEvent) {
        let ComponentEvent { object, type_id, is_behaviour } = event;
        let known = self.behaviours.iter().any(|e| (e.object, e.type_id) == (object, type_id));
        if is_behaviour && !known {
            self.behaviours.push(Entry { object, type_id, started: false });
        }
    }

    fn on_component_removed(&mut self, event: ComponentEvent) {
        if !event.is_behaviour {
            return;
        }
        if event.type_id == TypeId::of::<FileScripts>() {
            self.removed.push(event.object);
        }
        self.behaviours.retain(|e| (e.object, e.type_id) != (event.object, event.type_id));
    }
}

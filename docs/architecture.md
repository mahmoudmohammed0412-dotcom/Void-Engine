# How it works

The code has four parts. Each one only knows the parts below it.

```text
src/bin/editor.rs        the program: opens the start window or a project
  src/editor             the editor (crate VOID_editor)
    src/engine           the engine (crate VOID). It never uses the editor
      macros             #[derive(Behaviour)]: the fields of a script for the Inspector
```

A finished game is `src/bin/game.rs` with the engine, and nothing of the editor.

## The engine

| Folder in `src/engine` | What is in it |
|---|---|
| `core` | The window, and the names of keys and mouse buttons |
| `event`, `input` | Events, the keyboard, the mouse and gamepads |
| `audio` | Playing sounds with miniaudio. `AudioUpdates` in `ecs` does what the scripts ask |
| `render` | The main loop, thin wrappers of OpenGL, shadows, HDR and glow |
| `shader`, `texture`, `model`, `geometry` | What a picture is made of |
| `ecs`, `component` | Scenes, objects and their components |
| `physics` | Rapier: bodies, colliders, touching and raycasts |
| `scripting`, `lua`, `csharp`, `live_scripts.rs` | Running scripts, and loading new ones while the engine is open |
| `camera`, `view`, `sprite`, `skybox`, `ui` | Cameras, 2D, the sky and the UI of games |
| `scene_file`, `assets`, `game` | Saving scenes and prefabs, finding files, and starting a finished game |

## Objects and components

The `Scene` owns everything. An `EngineObject` is only a small number that you can copy. Its components
are in the `ComponentManager` of the scene, so there are no shared pointers, and a script asks its
context (`ctx`) for other objects. Systems go through the components in every frame: scripts first, then
physics, then drawing.

## How three languages work together

- **Rust** scripts compile to a library (`.dll`). When a file changes, the editor compiles it again,
  loads the new library and moves the values of the scripts to it.
- **C#** scripts run in .NET, which the engine starts inside itself.
- **Lua** scripts run in Lua 5.4, which is part of the engine.

For the scene and the Inspector they are all the same: a name with fields. So one object can have
scripts in all three languages, and fields can point from one to another.

## Errors

Loading returns `Result<T, EngineError>`. Who called it writes the error in the Console and goes on when
that is possible. A script with an error stops, but the game keeps running.

## Tests

```powershell
cargo test --workspace --lib
```

The tests also compile and run the examples of the guides for scripts, so the guides stay right.

## Other folders

| Folder | What is in it |
|---|---|
| `thirdparty` | All libraries, so a build needs no internet |
| `ShadersFiles` | The built-in shaders |
| `Assets` | The sample scenes, and the sky of new projects |
| `src/scripts` | The Rust scripts of the samples |
| `src/mincraft` | A small block game from the time of the Java engine. It needs a picture with blocks that is not in this repository |

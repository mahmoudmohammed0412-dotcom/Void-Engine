# Getting started

From the download to a cube that falls and turns red when it lands.

The easy way is the ready app from [Releases](https://github.com/mahmoudmohammed0412-dotcom/Void-Engine/releases): unpack it, open
`Void Engine.exe` and go on with [step 3](#3-make-a-project). Steps 1 and 2 are for building the engine
from its code.

## 1. Install what it needs

- Windows 10 or 11, 64 bit, with a graphics driver that has OpenGL
- [Rust](https://rustup.rs)
- [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/): choose
  **Desktop development with C++**
- For scripts in C#: the [.NET SDK](https://dotnet.microsoft.com/download), version 9 or newer
- To write code: [Zed](https://zed.dev). Scripts and shaders open in it from the editor. To use another
  program, put its path in the environment variable `ENGINE_CODE_EDITOR`

## 2. Start the editor

```powershell
git clone https://github.com/mahmoudmohammed0412-dotcom/Void-Engine.git
```

```powershell
cd Void-Engine
```

```powershell
cargo run
```

The first build takes several minutes, because it also compiles the libraries. After that the editor
starts at once. A click on the loading video skips it.

## 3. Make a project

The start window shows your projects. Choose **New Project**, give it a name and a folder. **Empty** starts with
nothing, and **With the samples** has scenes and scripts to look at. A project
looks like this:

```text
My Game/
  project.json     a folder with this file is a project
  build.json       the name, first scene and window of the finished game
  Assets/          everything your game uses, also the scripts
    Models/  Scenes/  Scripts/  Shaders/  Textures/  skybox/
  Builds/          the finished games
```

The editor also writes `Cargo.toml`, `Scripts.rs`, `Scripts.csproj` and `.luarc.json`. They tell your
code editor about the engine, so don't change them.

## 4. Let a cube fall

1. Right click in the **Hierarchy** and choose **3D Object > Plane**. Do it again with **Cube**.
2. Click the cube, and pull the green arrow in the **Scene** up.
3. In the **Inspector**, choose **Add Component** and add a **Rigidbody**. The cube and the plane
   already have a **Collider**, which every new 3D object gets.
4. Press **Play**, or Ctrl+P. The cube falls on the plane.
5. Press **Stop**. Everything is again where it was before Play.

## 5. Write a script

1. Right click in the **Project** panel and choose **Create > Lua Script**. Name it `Landed`.
2. Write this in Zed and save it:

   ```lua
   function on_collision_enter(other)
       object:get("Material").color = vec3(1, 0, 0)
   end
   ```

3. Drag the file from the **Project** panel on the cube, and press **Play**.

If something is wrong in a script, the **Console** panel shows the file and the line. A click
there opens it.

## 6. Save, and send it to a friend

Save the scene with Ctrl+S. Then choose **File > Build Game**. The finished game is in the `Builds`
folder of your project: see [Building](building.md).

## Where to go next

- [The editor](editor.md): all panels and keys
- The guides for scripts: [Lua](scripting-lua.md), [C#](scripting-csharp.md), [Rust](scripting.md)

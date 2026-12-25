# Building

## A game

1. Save your scenes.
2. Choose **File > Build Game**, or press Ctrl+B.
3. Set the name, the first scene and the size of the window, and build.

The finished game is a folder and a `.zip` in `Builds` in your project. **File > Show Builds** opens it.
Send the zip. The player unpacks it and starts the `.exe`, and doesn't need to install anything.

The game only gets the files that its scenes and scripts use. If a script loads a file whose name it puts
together while the game runs, read
[Files in a built game](scripting.md#files-in-a-built-game).

## The engine as an app

Others can use the editor without its source code. Open any project and choose
**File > Build Engine App**. It takes several minutes and makes `Void Engine.zip` in `Builds` in the
folder of the engine.

The app has everything inside: the editor, a ready program for games, and the compilers for Rust and C#.
The app itself can't build another app, so this menu item is only there when you start the engine from
its source code.

Windows may warn before it starts a program that is not signed. That is normal for new programs from the
internet, and it also happens with your games.

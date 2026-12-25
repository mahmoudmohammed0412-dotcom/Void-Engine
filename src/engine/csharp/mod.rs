//! Scripts in C#. The editor compiles them with the .NET SDK, and .NET runs inside this program.
//! The part of the engine that is written in C# is in `library`.

mod bridge;
mod clr;
mod csharp_host;
mod game_files;
mod sdk;
#[cfg(test)]
mod tests;

pub use csharp_host::CSharpHost;
pub use game_files::{FOLDER, game_library, pack};
pub use sdk::{APP_FOLDER, CompileError, LIBRARY_FILES, Sdk};

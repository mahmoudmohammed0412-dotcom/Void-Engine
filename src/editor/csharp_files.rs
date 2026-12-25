//! Makes new C# scripts, and the project file that Zed needs to know the types of the engine.

use std::path::{Path, PathBuf};

use super::asset_files::create_file;
use super::project::write_if_new;
use VOID::csharp::{LIBRARY_FILES, Sdk};

const TEMPLATE: &str = "\
using VOID;

public class NAME : Behaviour
{
    // Public fields show in the Inspector.
    public float speed = 5;

    // Runs once, before the first Update.
    void Start()
    {
    }

    // Runs every frame. Time.deltaTime is the time since the last one, in seconds.
    void Update()
    {
    }
}
";

const PROJECT_FILE: &str = "Scripts.csproj";
/// The C# part of the engine, for Zed.
const HELP: &str = "target/csharp/help";

/// Only for the help while typing. The editor compiles the scripts without it.
const PROJECT: &str = "\
<Project>
  <!-- Made by the editor, so Zed knows the types of the engine. The editor does not use it. -->
  <PropertyGroup>
    <BaseIntermediateOutputPath>target/csharp/project/</BaseIntermediateOutputPath>
    <OutputPath>target/csharp/project/</OutputPath>
  </PropertyGroup>
  <Import Project=\"Sdk.props\" Sdk=\"Microsoft.NET.Sdk\" />
  <PropertyGroup>
    <TargetFramework>netVERSION.0</TargetFramework>
    <LangVersion>latest</LangVersion>
    <AllowUnsafeBlocks>true</AllowUnsafeBlocks>
    <EnableDefaultItems>false</EnableDefaultItems>
    <GenerateAssemblyInfo>false</GenerateAssemblyInfo>
    <!-- the engine sets the fields -->
    <NoWarn>$(NoWarn);CS0649;IDE0051</NoWarn>
  </PropertyGroup>
  <ItemGroup>
    <Compile Include=\"Assits/**/*.cs\" />
    <Compile Include=\"HELP/*.cs\" />
  </ItemGroup>
  <Import Project=\"Sdk.targets\" Sdk=\"Microsoft.NET.Sdk\" />
</Project>
";

/// The files that tell Zed the types of the engine. They are new when the engine is.
pub(super) fn write_help(project: &Path, sdk: &Sdk) -> Result<(), String> {
    for (name, code) in LIBRARY_FILES {
        write_if_new(&project.join(HELP).join(name), code)?;
    }
    // last, because Zed reads the others when it finds this one
    let text = PROJECT.replace("VERSION", &sdk.version.to_string()).replace("HELP", HELP);
    write_if_new(&project.join(PROJECT_FILE), &text).map(drop)
}

pub(super) fn create_csharp(
    path: &Path,
    name: &str,
    project: Option<&Path>,
) -> Result<PathBuf, String> {
    // better now than after the user wrote the script
    let sdk = Sdk::find()?;
    let path = create_file(path, &TEMPLATE.replace("NAME", name))?;
    if let Some(project) = project {
        write_help(project, &sdk)?;
    }
    Ok(path)
}

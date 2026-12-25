using System;
using System.Collections.Generic;
using System.IO;
using System.Reflection.Metadata;
using System.Reflection.PortableExecutable;

/// <summary>
/// Writes the files of .NET that some libraries need, so a game does not have to bring all.
/// The first argument is the folder of .NET, the others are the libraries.
/// </summary>
internal static class Needed
{
    private static void Main(string[] arguments)
    {
        string runtime = arguments[0];
        var waiting = new Queue<string>(arguments[1..]);
        var found = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        while (waiting.TryDequeue(out string path))
        {
            using var file = new PEReader(File.OpenRead(path));
            MetadataReader reader = file.GetMetadataReader();
            foreach (AssemblyReferenceHandle handle in reader.AssemblyReferences)
            {
                string name = reader.GetString(reader.GetAssemblyReference(handle).Name);
                string needed = Path.Combine(runtime, name + ".dll");
                if (File.Exists(needed) && found.Add(needed))
                    waiting.Enqueue(needed);
            }
        }
        foreach (string path in found)
        {
            Console.WriteLine(Path.GetFileName(path));
            string native = Path.ChangeExtension(path, ".Native.dll");
            if (File.Exists(native))
                Console.WriteLine(Path.GetFileName(native));
        }
    }
}

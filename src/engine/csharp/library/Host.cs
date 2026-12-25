using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Reflection;
using System.Runtime.InteropServices;
using System.Runtime.Loader;

namespace VOID;

/// <summary>A script of one object.</summary>
internal sealed class Instance
{
    public ScriptType type;
    public Behaviour script;
    private readonly Action<EngineObject>[] calls = new Action<EngineObject>[Enum.GetValues<ScriptCall>().Length];

    public Instance(ScriptType type, EngineObject target)
    {
        Change(type, type.Create(), target);
    }

    public void Change(ScriptType type, Behaviour script, EngineObject target)
    {
        this.type = type;
        this.script = script;
        script.engineObject = target;
        for (int i = 0; i < calls.Length; i++)
            calls[i] = type.Bind(script, (ScriptCall)i);
    }

    public void Call(ScriptCall call, EngineObject other) => calls[(int)call]?.Invoke(other);
}

/// <summary>Owns the running scripts. Rust calls the methods at the end.</summary>
internal static unsafe class Host
{
    private static AssemblyLoadContext context;
    private static Dictionary<string, ScriptType> types = [];
    private static readonly Dictionary<uint, Dictionary<string, Instance>> objects = [];

    private static Instance FindInstance(uint id, string name) =>
        objects.TryGetValue(id, out var scripts) && scripts.TryGetValue(name, out Instance instance) ? instance : null;

    /// <summary>Also finds a script by its base class.</summary>
    public static Behaviour Find(uint id, Type type)
    {
        Instance instance = FindInstance(id, type.Name);
        if (instance != null || !objects.TryGetValue(id, out var scripts))
            return instance?.script;
        foreach (Instance other in scripts.Values)
            if (type.IsInstanceOfType(other.script))
                return other.script;
        return null;
    }

    public static bool Has(Behaviour script) =>
        script.engineObject is not null
        && FindInstance(script.engineObject.id, script.partName)?.script == (object)script;

    /// <summary>The component of an object for a field, or null.</summary>
    public static Component FindComponent(EngineObject target, Type type)
    {
        if (typeof(Behaviour).IsAssignableFrom(type))
        {
            Engine.Call(Function.FindScript, target, type.Name);
            return Find(target.id, type);
        }
        if (!Engine.Call(Function.HasComponent, target, type.Name))
            return null;
        var component = (Component)Activator.CreateInstance(type);
        component.engineObject = target;
        return component;
    }

    private static void LoadScripts(string path)
    {
        var next = new AssemblyLoadContext("Scripts", true);
        // from memory, so the compiler can write the file again
        using var code = new MemoryStream(File.ReadAllBytes(path));
        string symbols = Path.ChangeExtension(path, ".pdb");
        using var lines = File.Exists(symbols) ? new MemoryStream(File.ReadAllBytes(symbols)) : null;
        Assembly assembly = next.LoadFromStream(code, lines);

        var nextTypes = new Dictionary<string, ScriptType>();
        foreach (Type type in assembly.GetTypes())
        {
            if (type.IsAbstract || type.IsGenericType || !typeof(Behaviour).IsAssignableFrom(type))
                continue;
            try
            {
                nextTypes[type.Name] = new ScriptType(type);
            }
            catch (Exception error)
            {
                // the other scripts still work
                Report(error, $"{type.Name} can not be used: ", true);
            }
        }

        MoveInstances(nextTypes);
        types = nextTypes;
        context?.Unload();
        context = next;
        foreach (ScriptType type in types.Values)
        {
            Engine.Call(Function.AddType, type.type.Name);
            AddFields(type, type.template);
        }
    }

    /// <summary>The running scripts go on with the new code and keep their values.</summary>
    private static void MoveInstances(Dictionary<string, ScriptType> nextTypes)
    {
        var moves = new List<(Instance instance, ScriptType type, Behaviour script)>();
        var renewed = new Dictionary<object, object>(ReferenceEqualityComparer.Instance);
        foreach (var (id, scripts) in objects)
        {
            foreach (var (name, instance) in scripts)
            {
                if (!nextTypes.TryGetValue(name, out ScriptType type))
                {
                    scripts.Remove(name);
                    Engine.Call(Function.ForgetScript, new EngineObject(id), name);
                    continue;
                }
                Behaviour script = type.Create();
                renewed[instance.script] = script;
                moves.Add((instance, type, script));
            }
        }

        // a reference to another script becomes one to its new version
        object Renew(object value)
        {
            if (value is Behaviour)
                return renewed.GetValueOrDefault(value);
            // the code of the old scripts must not stay
            return value is null or Delegate || value.GetType().IsCollectible ? null : value;
        }

        foreach (var (instance, type, script) in moves)
        {
            type.Move(instance.type, instance.script, script, Renew);
            instance.Change(type, script, instance.script.engineObject);
        }
    }

    private static void AddFields(ScriptType type, Behaviour script)
    {
        foreach (FieldInfo field in type.shown)
            Engine.Call(Function.AddField, field.Name, ScriptType.Read(field, script), ScriptType.NeededBy(field));
    }

    /// <summary>Tells Rust what went wrong, with the line of the script.</summary>
    private static void Report(Exception error, string start = "", bool isLog = false)
    {
        while (error is TargetInvocationException or TypeInitializationException && error.InnerException != null)
            error = error.InnerException;
        string file = null;
        int line = 0;
        foreach (StackFrame frame in new StackTrace(error, true).GetFrames())
        {
            if (frame.GetMethod()?.Module.Assembly == typeof(Host).Assembly || frame.GetFileName() == null)
                continue;
            file = frame.GetFileName();
            line = frame.GetFileLineNumber();
            break;
        }
        // the names of C# help to search for the error
        string text = error is EngineException ? error.Message : $"{error.GetType().Name}: {error.Message}";
        if (isLog)
            Engine.Call(Function.Log, 2, start + text, file ?? "", line);
        else
            Engine.Call(Function.Fail, start + text, file, line);
    }

    private static string Text(byte* data, int length) => Marshal.PtrToStringUTF8((nint)data, length);

    private static int Try(Action action)
    {
        try
        {
            action();
            return 1;
        }
        catch (Exception error)
        {
            Report(error);
            return 0;
        }
    }

    [UnmanagedCallersOnly]
    private static void Connect(nint function) => Engine.Connect(function);

    [UnmanagedCallersOnly]
    private static int Load(byte* path, int length)
    {
        string file = Text(path, length);
        return Try(() => LoadScripts(file));
    }

    /// <summary>Makes the script of an object, without calling it.</summary>
    [UnmanagedCallersOnly]
    private static int Create(uint id, byte* name, int length)
    {
        string script = Text(name, length);
        return Try(() =>
        {
            if (!objects.TryGetValue(id, out var scripts))
                objects[id] = scripts = [];
            scripts[script] = new Instance(types[script], new EngineObject(id));
        });
    }

    [UnmanagedCallersOnly]
    private static int Run(uint id, byte* name, int length, int call, uint other)
    {
        try
        {
            var kind = (ScriptCall)call;
            bool hasOther = kind is >= ScriptCall.CollisionEnter and <= ScriptCall.TriggerExit;
            Instance instance = FindInstance(id, NameOf(name, length));
            instance?.Call(kind, hasOther ? new EngineObject(other) : null);
            return 1;
        }
        catch (Exception error)
        {
            Report(error);
            return 0;
        }
    }

    /// <summary>The name of a known script, without a new string in every frame.</summary>
    private static string NameOf(byte* data, int length)
    {
        Span<char> letters = stackalloc char[length];
        int count = System.Text.Encoding.UTF8.GetChars(new ReadOnlySpan<byte>(data, length), letters);
        var known = types.GetAlternateLookup<ReadOnlySpan<char>>();
        return known.TryGetValue(letters[..count], out string name, out _) ? name : letters[..count].ToString();
    }

    [UnmanagedCallersOnly]
    private static int SetField(uint id, byte* name, int length, byte* field, int fieldLength, NativeValue* value)
    {
        Instance instance = FindInstance(id, Text(name, length));
        string fieldName = Text(field, fieldLength);
        var wanted = new Value(*value);
        return Try(() =>
        {
            FieldInfo found = instance?.type.FindShown(fieldName);
            if (found != null)
                ScriptType.Write(found, instance.script, wanted);
        });
    }

    [UnmanagedCallersOnly]
    private static int Fields(uint id, byte* name, int length)
    {
        Instance instance = FindInstance(id, Text(name, length));
        return Try(() =>
        {
            if (instance != null)
                AddFields(instance.type, instance.script);
        });
    }

    [UnmanagedCallersOnly]
    private static void Remove(uint id, byte* name, int length)
    {
        if (objects.TryGetValue(id, out var scripts))
            scripts.Remove(Text(name, length));
    }

    [UnmanagedCallersOnly]
    private static void Forget(uint id) => objects.Remove(id);

    [UnmanagedCallersOnly]
    private static void Clear() => objects.Clear();
}

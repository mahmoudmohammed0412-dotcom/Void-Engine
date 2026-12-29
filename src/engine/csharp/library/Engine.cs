using System;
using System.Runtime.InteropServices;
using System.Text;

namespace VOID;

/// <summary>An error of the engine, such as a wrong name of a scene object.</summary>
public sealed class EngineException : Exception
{
    public EngineException(string text) : base(text) { }
}

/// <summary>The numbers are the same as in src/engine/csharp/bridge.rs.</summary>
internal enum Function
{
    Get, Set,
    HasComponent, AddComponent, RemoveComponent, IsEnabled, SetEnabled,
    Push, Particles, Effect, Source, PlaySound, Gamepad, Vibrate, Network, LookAt,
    Exists, GetName, SetName, IsActive, SetActive, GetLayer, SetLayer, GetParent, SetParent, Children, Destroy, Copy,
    FindScript, AddScript, RemoveScript,
    Find, Create, Spawn, Objects, LoadScene, Quit, SetBackground, Sky, SetSky, SelectedButton, SelectButton, Raycast, Raycast2D,
    Key, AnyKey, MouseButton, MousePlace, ShowCursor, IsCursorVisible,
    DeltaTime, TotalTime, RealDeltaTime, TimeScale, SetTimeScale,
    Log,
    AddType, AddField, Fail, ForgetScript,
}

internal enum ValueKind { None, Bool, Number, Whole, Text, Vector2, Vector3, Vector4, Object, Objects }

[StructLayout(LayoutKind.Sequential)]
internal unsafe struct NativeValue
{
    public int kind;
    public int length;
    public uint id;
    public int unused;
    public float x, y, z, w;
    public double number;
    public byte* data;
}

/// <summary>Any value that the engine and a script can give each other.</summary>
public readonly struct Value
{
    internal readonly ValueKind kind;
    internal readonly string text;
    internal readonly uint id;
    internal readonly Vector4 vector;
    internal readonly double number;

    private Value(ValueKind kind, double number = 0, string text = null, Vector4 vector = default, uint id = 0)
    {
        this.kind = kind;
        this.number = number;
        this.text = text;
        this.vector = vector;
        this.id = id;
    }

    internal unsafe Value(in NativeValue value)
    {
        kind = (ValueKind)value.kind;
        number = value.number;
        id = value.id;
        vector = new Vector4(value.x, value.y, value.z, value.w);
        text = kind == ValueKind.Text ? Encoding.UTF8.GetString(value.data, value.length) : null;
    }

    public bool isNone => kind == ValueKind.None;

    private EngineException Not(string wanted) => new($"the value is {kind}, not {wanted}");

    private double AsNumber() =>
        kind is ValueKind.Number or ValueKind.Whole ? number : throw Not("a number");

    public static implicit operator Value(bool value) => new(ValueKind.Bool, value ? 1 : 0);
    public static implicit operator Value(int value) => new(ValueKind.Whole, value);
    public static implicit operator Value(float value) => new(ValueKind.Number, value);
    public static implicit operator Value(string value) =>
        value == null ? default : new(ValueKind.Text, text: value);
    public static implicit operator Value(Vector2 value) =>
        new(ValueKind.Vector2, vector: new Vector4(value.x, value.y, 0, 0));
    public static implicit operator Value(Vector3 value) =>
        new(ValueKind.Vector3, vector: new Vector4(value.x, value.y, value.z, 0));
    public static implicit operator Value(Vector4 value) => new(ValueKind.Vector4, vector: value);
    public static implicit operator Value(EngineObject value) =>
        value is null ? default : new(ValueKind.Object, id: value.id);

    public static implicit operator bool(Value value) =>
        value.kind == ValueKind.Bool ? value.number != 0 : throw value.Not("a bool");
    public static implicit operator int(Value value) => (int)value.AsNumber();
    public static implicit operator float(Value value) => (float)value.AsNumber();
    public static implicit operator string(Value value) =>
        value.kind is ValueKind.Text or ValueKind.None ? value.text : throw value.Not("a text");
    public static implicit operator Vector2(Value value) =>
        value.kind == ValueKind.Vector2 ? new Vector2(value.vector.x, value.vector.y) : throw value.Not("a Vector2");
    public static implicit operator Vector3(Value value) =>
        value.kind == ValueKind.Vector3
            ? new Vector3(value.vector.x, value.vector.y, value.vector.z)
            : throw value.Not("a Vector3");
    public static implicit operator Vector4(Value value) =>
        value.kind == ValueKind.Vector4 ? value.vector : throw value.Not("a Vector4");
    public static implicit operator EngineObject(Value value) => value.kind switch
    {
        ValueKind.Object => new EngineObject(value.id),
        ValueKind.None => null,
        _ => throw value.Not("an object"),
    };
}

/// <summary>The only place that calls the engine.</summary>
internal static unsafe class Engine
{
    private const int StackBytes = 512;
    /// <summary>A raycast has the most results.</summary>
    private const int Results = 4;

    private static delegate* unmanaged<int, NativeValue*, int, NativeValue*, int> call;

    public static void Connect(nint function) =>
        call = (delegate* unmanaged<int, NativeValue*, int, NativeValue*, int>)function;

    public static Value Call(Function function, params ReadOnlySpan<Value> arguments)
    {
        NativeValue* results = stackalloc NativeValue[Results];
        Run(function, arguments, results);
        return new Value(results[0]);
    }

    public static Value[] CallMany(Function function, params ReadOnlySpan<Value> arguments)
    {
        NativeValue* results = stackalloc NativeValue[Results];
        Run(function, arguments, results);
        var values = new Value[Results];
        for (int i = 0; i < Results; i++)
            values[i] = new Value(results[i]);
        return values;
    }

    public static EngineObject[] CallObjects(Function function, params ReadOnlySpan<Value> arguments)
    {
        NativeValue* results = stackalloc NativeValue[Results];
        Run(function, arguments, results);
        var objects = new EngineObject[results[0].length];
        uint* ids = (uint*)results[0].data;
        for (int i = 0; i < objects.Length; i++)
            objects[i] = new EngineObject(ids[i]);
        return objects;
    }

    private static void Run(Function function, ReadOnlySpan<Value> arguments, NativeValue* results)
    {
        int size = 0;
        foreach (ref readonly Value argument in arguments)
            if (argument.text != null)
                size += Encoding.UTF8.GetMaxByteCount(argument.text.Length);

        Span<byte> bytes = size <= StackBytes ? stackalloc byte[StackBytes] : new byte[size];
        NativeValue* values = stackalloc NativeValue[arguments.Length + 1];
        fixed (byte* start = bytes)
        {
            int used = 0;
            for (int i = 0; i < arguments.Length; i++)
            {
                ref readonly Value argument = ref arguments[i];
                values[i] = new NativeValue
                {
                    kind = (int)argument.kind,
                    id = argument.id,
                    x = argument.vector.x,
                    y = argument.vector.y,
                    z = argument.vector.z,
                    w = argument.vector.w,
                    number = argument.number,
                    data = start + used,
                };
                if (argument.text == null)
                    continue;
                int length = Encoding.UTF8.GetBytes(argument.text, bytes[used..]);
                values[i].length = length;
                used += length;
            }
            if (call((int)function, values, arguments.Length, results) == 0)
                throw new EngineException(new Value(results[0]));
        }
    }
}

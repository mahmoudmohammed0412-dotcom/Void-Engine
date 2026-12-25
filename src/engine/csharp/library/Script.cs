using System;
using System.Collections.Generic;
using System.Reflection;

namespace VOID;

/// <summary>The same order as `Call` in src/engine/csharp/clr.rs.</summary>
internal enum ScriptCall { Start, Update, CollisionEnter, CollisionExit, TriggerEnter, TriggerExit, Click }

/// <summary>What the engine must know about one class of the scripts.</summary>
internal sealed class ScriptType
{
    private const BindingFlags Members =
        BindingFlags.Instance | BindingFlags.Public | BindingFlags.NonPublic | BindingFlags.DeclaredOnly;

    private static readonly string[] CallNames =
    [
        "Start", "Update", "OnCollisionEnter", "OnCollisionExit", "OnTriggerEnter", "OnTriggerExit", "OnClick",
    ];

    public readonly Type type;
    public readonly List<FieldInfo> shown = [];
    /// <summary>Has the values that are written in the file.</summary>
    public readonly Behaviour template;
    private readonly List<FieldInfo> all = [];
    private readonly MethodInfo[] methods = new MethodInfo[CallNames.Length];

    public ScriptType(Type type)
    {
        this.type = type;
        for (Type part = type; part != typeof(Behaviour); part = part.BaseType)
        {
            // the fields of the base class come first
            shown.InsertRange(0, Array.FindAll(part.GetFields(Members), IsShown));
            all.AddRange(part.GetFields(Members));
            for (int i = 0; i < CallNames.Length; i++)
                methods[i] ??= FindMethod(part, (ScriptCall)i);
        }
        template = Create();
    }

    public Behaviour Create() => (Behaviour)Activator.CreateInstance(type);

    private static bool IsShown(FieldInfo field)
    {
        bool wanted = field.IsPublic
            ? !field.IsDefined(typeof(HideInInspectorAttribute))
            : field.IsDefined(typeof(SerializeFieldAttribute));
        return wanted && !field.IsInitOnly && IsKnown(field.FieldType);
    }

    private static bool IsKnown(Type type) =>
        type == typeof(int) || type == typeof(float) || type == typeof(bool) || type == typeof(string)
        || type == typeof(Vector3) || IsReference(type);

    private static bool IsReference(Type type) =>
        type == typeof(EngineObject)
        || typeof(Component).IsAssignableFrom(type) && !type.IsAbstract && type != typeof(RustScript);

    /// <summary>The component that a chosen object must have.</summary>
    public static string NeededBy(FieldInfo field) =>
        typeof(Component).IsAssignableFrom(field.FieldType) ? field.FieldType.Name : null;

    /// <summary>Unity's names with 2D work too.</summary>
    private static bool HasName(MethodInfo method, ScriptCall call)
    {
        string name = CallNames[(int)call];
        bool touches = call is >= ScriptCall.CollisionEnter and <= ScriptCall.TriggerExit;
        return method.Name == name || touches && method.Name == name + "2D";
    }

    private static MethodInfo FindMethod(Type part, ScriptCall call)
    {
        bool hasOther = call is >= ScriptCall.CollisionEnter and <= ScriptCall.TriggerExit;
        foreach (MethodInfo method in part.GetMethods(Members))
        {
            if (!HasName(method, call) || method.ReturnType != typeof(void) || method.IsGenericMethod)
                continue;
            ParameterInfo[] parameters = method.GetParameters();
            bool fits = parameters.Length == 0
                || hasOther && parameters.Length == 1 && parameters[0].ParameterType == typeof(EngineObject);
            if (fits)
                return method;
        }
        return null;
    }

    /// <summary>A delegate is much faster than MethodInfo.Invoke. null when there is no such method.</summary>
    public Action<EngineObject> Bind(Behaviour script, ScriptCall call)
    {
        MethodInfo method = methods[(int)call];
        if (method == null)
            return null;
        if (method.GetParameters().Length == 1)
            return method.CreateDelegate<Action<EngineObject>>(script);
        var action = method.CreateDelegate<Action>(script);
        return _ => action();
    }

    public FieldInfo FindShown(string name) => shown.Find(field => field.Name == name);

    /// <summary>What the inspector shows of a field.</summary>
    public static Value Read(FieldInfo field, Behaviour script) => field.GetValue(script) switch
    {
        int value => value,
        float value => value,
        bool value => value,
        Vector3 value => value,
        string value => value,
        EngineObject value => value,
        Component value => value.engineObject,
        _ => field.FieldType == typeof(string) ? "" : default(Value),
    };

    private static bool IsNumber(Value value) => value.kind is ValueKind.Number or ValueKind.Whole;

    /// <summary>False when the value has another type.</summary>
    public static bool Write(FieldInfo field, Behaviour script, Value value)
    {
        Type type = field.FieldType;
        object result;
        if (IsReference(type))
        {
            if (value.kind is not (ValueKind.Object or ValueKind.None))
                return false;
            EngineObject target = value;
            result = target ? target : null;
            if (result != null && type != typeof(EngineObject))
                result = Host.FindComponent(target, type);
        }
        else if (type == typeof(int) && IsNumber(value))
            result = (int)value;
        else if (type == typeof(float) && IsNumber(value))
            result = (float)value;
        else if (type == typeof(bool) && value.kind == ValueKind.Bool)
            result = (bool)value;
        else if (type == typeof(string) && value.kind == ValueKind.Text)
            result = (string)value;
        else if (type == typeof(Vector3) && value.kind == ValueKind.Vector3)
            result = (Vector3)value;
        else
            return false;
        field.SetValue(script, result);
        return true;
    }

    /// <summary>
    /// Gives the values of a running script to the one with the new code. A value that nobody
    /// changed takes the new one of the file.
    /// </summary>
    public void Move(ScriptType old, Behaviour from, Behaviour to, Func<object, object> renew)
    {
        foreach (FieldInfo field in all)
        {
            FieldInfo before = old.all.Find(other =>
                other.Name == field.Name && other.DeclaringType.Name == field.DeclaringType.Name);
            if (before == null)
                continue;
            object value = before.GetValue(from);
            if (Equals(value, before.GetValue(old.template)))
                continue;
            value = renew(value);
            if (value != null && field.FieldType.IsInstanceOfType(value))
                field.SetValue(to, value);
        }
    }
}

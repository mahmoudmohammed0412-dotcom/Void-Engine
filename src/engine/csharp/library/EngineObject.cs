using System;

namespace VOID;

/// <summary>An object of the scene.</summary>
public sealed class EngineObject
{
    internal readonly uint id;
    private Transform place;

    internal EngineObject(uint id)
    {
        this.id = id;
    }

    /// <summary>False after it was destroyed. <c>if (target)</c> asks the same.</summary>
    public bool exists => Engine.Call(Function.Exists, this);

    public string name
    {
        get => Engine.Call(Function.GetName, this);
        set => Engine.Call(Function.SetName, this, value);
    }

    public bool active
    {
        get => Engine.Call(Function.IsActive, this);
        set => Engine.Call(Function.SetActive, this, value);
    }

    /// <summary>From 0 to 15. Cameras choose which layers they see.</summary>
    public int layer
    {
        get => Engine.Call(Function.GetLayer, this);
        set => Engine.Call(Function.SetLayer, this, value);
    }

    /// <summary>null when it has none.</summary>
    public EngineObject parent
    {
        get => Engine.Call(Function.GetParent, this);
        set => Engine.Call(Function.SetParent, this, value);
    }

    public EngineObject[] children => Engine.CallObjects(Function.Children, this);

    public Transform transform => place ??= new Transform { engineObject = this };

    /// <summary>A component or a script in C#, or null.</summary>
    public T GetComponent<T>() where T : Component
    {
        if (typeof(Behaviour).IsAssignableFrom(typeof(T)))
        {
            Engine.Call(Function.FindScript, this, typeof(T).Name);
            return Host.Find(id, typeof(T)) as T;
        }
        if (!Engine.Call(Function.HasComponent, this, typeof(T).Name))
            return null;
        var component = Activator.CreateInstance<T>();
        component.engineObject = this;
        return component;
    }

    /// <summary>Returns the one that is there when the object already has it.</summary>
    public T AddComponent<T>() where T : Component
    {
        bool isScript = typeof(Behaviour).IsAssignableFrom(typeof(T));
        Engine.Call(isScript ? Function.AddScript : Function.AddComponent, this, typeof(T).Name);
        return GetComponent<T>();
    }

    public void RemoveComponent<T>() where T : Component
    {
        bool isScript = typeof(Behaviour).IsAssignableFrom(typeof(T));
        Engine.Call(isScript ? Function.RemoveScript : Function.RemoveComponent, this, typeof(T).Name);
    }

    /// <summary>A script in Rust, or null.</summary>
    public RustScript GetRustScript(string name) =>
        Engine.Call(Function.HasComponent, this, name) ? new RustScript(this, name) : null;

    /// <summary>A copy of the object and everything below it. Scripts in Rust are left out.</summary>
    public EngineObject Clone(string name = null) => Engine.Call(Function.Copy, this, name);

    public void Destroy() => Engine.Call(Function.Destroy, this);

    /// <summary>A destroyed object is the same as null.</summary>
    public static bool operator ==(EngineObject a, EngineObject b)
    {
        if (a is null)
            return b is null || !b.exists;
        if (b is null)
            return !a.exists;
        return a.id == b.id;
    }

    public static bool operator !=(EngineObject a, EngineObject b) => !(a == b);
    public static implicit operator bool(EngineObject target) => target is not null && target.exists;
    public override bool Equals(object other) => other is EngineObject target && id == target.id;
    public override int GetHashCode() => (int)id;
    public override string ToString() => exists ? name : "a destroyed object";
}

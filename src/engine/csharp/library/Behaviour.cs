using System;

namespace VOID;

/// <summary>Shows a field in the Inspector that is not public.</summary>
[AttributeUsage(AttributeTargets.Field)]
public sealed class SerializeFieldAttribute : Attribute { }

/// <summary>A public field that the Inspector does not show.</summary>
[AttributeUsage(AttributeTargets.Field)]
public sealed class HideInInspectorAttribute : Attribute { }

/// <summary>
/// The base of your scripts. The class has the name of its file. The engine calls these methods
/// when the script has them, they can be private:
/// <c>Start()</c>, <c>Update()</c>, <c>OnClick()</c>, <c>OnCollisionEnter(EngineObject other)</c>,
/// <c>OnCollisionExit</c>, <c>OnTriggerEnter</c> and <c>OnTriggerExit</c>.
/// </summary>
public abstract class Behaviour : Component
{
    internal override bool exists => Host.Has(this) && engineObject.exists;

    /// <summary>A copy of a prefab, such as "Enemy" for Prefabs/Enemy.prefab.</summary>
    public static EngineObject Instantiate(string prefab) => Scene.Spawn(prefab);
    public static EngineObject Instantiate(string prefab, Vector3 position) => Scene.Spawn(prefab, position);

    public static void Destroy(EngineObject target) => target.Destroy();

    /// <summary>A copy of an object at the same place.</summary>
    public static EngineObject Instantiate(EngineObject original, string name = null) =>
        original.Clone(name);

    public static EngineObject Instantiate(EngineObject original, Vector3 position)
    {
        EngineObject copy = original.Clone();
        copy.transform.position = position;
        return copy;
    }
}

using System;

namespace VOID;

public struct Vector2 : IEquatable<Vector2>
{
    public float x, y;

    public Vector2(float x, float y)
    {
        this.x = x;
        this.y = y;
    }

    public static Vector2 zero => new(0, 0);
    public static Vector2 one => new(1, 1);
    public static Vector2 right => new(1, 0);
    public static Vector2 left => new(-1, 0);
    public static Vector2 up => new(0, 1);
    public static Vector2 down => new(0, -1);

    public readonly float magnitude => MathF.Sqrt(Dot(this, this));
    /// <summary>The same direction with the length 1. Zero stays zero.</summary>
    public readonly Vector2 normalized => magnitude > 0 ? this / magnitude : zero;

    public static float Dot(Vector2 a, Vector2 b) => a.x * b.x + a.y * b.y;
    public static float Distance(Vector2 a, Vector2 b) => (a - b).magnitude;
    /// <summary>0 is a, 1 is b, and 0.5 is the middle.</summary>
    public static Vector2 Lerp(Vector2 a, Vector2 b, float part) => a + (b - a) * part;

    public static Vector2 operator +(Vector2 a, Vector2 b) => new(a.x + b.x, a.y + b.y);
    public static Vector2 operator -(Vector2 a, Vector2 b) => new(a.x - b.x, a.y - b.y);
    public static Vector2 operator *(Vector2 a, Vector2 b) => new(a.x * b.x, a.y * b.y);
    public static Vector2 operator -(Vector2 a) => new(-a.x, -a.y);
    public static Vector2 operator *(Vector2 a, float b) => new(a.x * b, a.y * b);
    public static Vector2 operator *(float a, Vector2 b) => b * a;
    public static Vector2 operator /(Vector2 a, float b) => new(a.x / b, a.y / b);
    public static bool operator ==(Vector2 a, Vector2 b) => a.x == b.x && a.y == b.y;
    public static bool operator !=(Vector2 a, Vector2 b) => !(a == b);

    public readonly bool Equals(Vector2 other) => this == other;
    public override readonly bool Equals(object other) => other is Vector2 vector && this == vector;
    public override readonly int GetHashCode() => HashCode.Combine(x, y);
    public override readonly string ToString() => FormattableString.Invariant($"({x}, {y})");
}

public struct Vector3 : IEquatable<Vector3>
{
    public float x, y, z;

    public Vector3(float x, float y, float z)
    {
        this.x = x;
        this.y = y;
        this.z = z;
    }

    public static Vector3 zero => new(0, 0, 0);
    public static Vector3 one => new(1, 1, 1);
    public static Vector3 right => new(1, 0, 0);
    public static Vector3 left => new(-1, 0, 0);
    public static Vector3 up => new(0, 1, 0);
    public static Vector3 down => new(0, -1, 0);
    /// <summary>Away from the viewer. It is -z in this engine.</summary>
    public static Vector3 forward => new(0, 0, -1);
    public static Vector3 back => new(0, 0, 1);

    public readonly float magnitude => MathF.Sqrt(Dot(this, this));
    /// <summary>The same direction with the length 1. Zero stays zero.</summary>
    public readonly Vector3 normalized => magnitude > 0 ? this / magnitude : zero;

    public static float Dot(Vector3 a, Vector3 b) => a.x * b.x + a.y * b.y + a.z * b.z;
    public static float Distance(Vector3 a, Vector3 b) => (a - b).magnitude;
    /// <summary>0 is a, 1 is b, and 0.5 is the middle.</summary>
    public static Vector3 Lerp(Vector3 a, Vector3 b, float part) => a + (b - a) * part;
    public static Vector3 Cross(Vector3 a, Vector3 b) =>
        new(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x);

    public static Vector3 operator +(Vector3 a, Vector3 b) => new(a.x + b.x, a.y + b.y, a.z + b.z);
    public static Vector3 operator -(Vector3 a, Vector3 b) => new(a.x - b.x, a.y - b.y, a.z - b.z);
    public static Vector3 operator *(Vector3 a, Vector3 b) => new(a.x * b.x, a.y * b.y, a.z * b.z);
    public static Vector3 operator -(Vector3 a) => new(-a.x, -a.y, -a.z);
    public static Vector3 operator *(Vector3 a, float b) => new(a.x * b, a.y * b, a.z * b);
    public static Vector3 operator *(float a, Vector3 b) => b * a;
    public static Vector3 operator /(Vector3 a, float b) => new(a.x / b, a.y / b, a.z / b);
    public static bool operator ==(Vector3 a, Vector3 b) => a.x == b.x && a.y == b.y && a.z == b.z;
    public static bool operator !=(Vector3 a, Vector3 b) => !(a == b);

    public readonly bool Equals(Vector3 other) => this == other;
    public override readonly bool Equals(object other) => other is Vector3 vector && this == vector;
    public override readonly int GetHashCode() => HashCode.Combine(x, y, z);
    public override readonly string ToString() => FormattableString.Invariant($"({x}, {y}, {z})");
}

public struct Vector4 : IEquatable<Vector4>
{
    public float x, y, z, w;

    public Vector4(float x, float y, float z, float w)
    {
        this.x = x;
        this.y = y;
        this.z = z;
        this.w = w;
    }

    public static Vector4 zero => new(0, 0, 0, 0);
    public static Vector4 one => new(1, 1, 1, 1);

    public readonly float magnitude => MathF.Sqrt(Dot(this, this));
    /// <summary>The same direction with the length 1. Zero stays zero.</summary>
    public readonly Vector4 normalized => magnitude > 0 ? this / magnitude : zero;

    public static float Dot(Vector4 a, Vector4 b) => a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w;
    public static float Distance(Vector4 a, Vector4 b) => (a - b).magnitude;
    /// <summary>0 is a, 1 is b, and 0.5 is the middle.</summary>
    public static Vector4 Lerp(Vector4 a, Vector4 b, float part) => a + (b - a) * part;

    public static Vector4 operator +(Vector4 a, Vector4 b) => new(a.x + b.x, a.y + b.y, a.z + b.z, a.w + b.w);
    public static Vector4 operator -(Vector4 a, Vector4 b) => new(a.x - b.x, a.y - b.y, a.z - b.z, a.w - b.w);
    public static Vector4 operator *(Vector4 a, Vector4 b) => new(a.x * b.x, a.y * b.y, a.z * b.z, a.w * b.w);
    public static Vector4 operator -(Vector4 a) => new(-a.x, -a.y, -a.z, -a.w);
    public static Vector4 operator *(Vector4 a, float b) => new(a.x * b, a.y * b, a.z * b, a.w * b);
    public static Vector4 operator *(float a, Vector4 b) => b * a;
    public static Vector4 operator /(Vector4 a, float b) => new(a.x / b, a.y / b, a.z / b, a.w / b);
    public static bool operator ==(Vector4 a, Vector4 b) => a.x == b.x && a.y == b.y && a.z == b.z && a.w == b.w;
    public static bool operator !=(Vector4 a, Vector4 b) => !(a == b);

    public readonly bool Equals(Vector4 other) => this == other;
    public override readonly bool Equals(object other) => other is Vector4 vector && this == vector;
    public override readonly int GetHashCode() => HashCode.Combine(x, y, z, w);
    public override readonly string ToString() => FormattableString.Invariant($"({x}, {y}, {z}, {w})");
}

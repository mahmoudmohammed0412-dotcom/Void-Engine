using System;
using VOID;

public class Test_C : Behaviour
{
    // Public fields show in the Inspector.
    public float speed = 5;
    public Vector3 force;
    public Rigidbody rd;
    // Runs once, before the first Update.
    void Start()
    {
        rd = engineObject.GetComponent<Rigidbody>();
    }

    // Runs every frame. Time.deltaTime is the time since the last one, in seconds.
    void Update()
    {
        if(Input.IsKeyPressed(KeyCode.H))
        {
            rd.AddImpulse(force);
        }
    }
}

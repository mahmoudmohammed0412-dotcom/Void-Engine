-- Turns its object. Click a value in the Inspector to change it, also while the game plays.
speed = vec3(0, 90, 0)

-- Goes up and down by this much.
height = 0

local start_y = 0

function start()
    start_y = transform.position.y
end

function update(dt)
    transform.rotation = transform.rotation + speed * dt
    if height ~= 0 then
        transform.position.y = start_y + math.sin(time.total() * 2) * height
    end
end

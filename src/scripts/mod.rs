mod abdo;
mod ball_control;
mod ball_shooter;
mod click_counter;
mod ecs_test;
mod el_fathy;
mod follow;
mod light_finder;
mod move_cube;
mod movement;
mod player_2d;
mod script;
mod shape_changer;
mod test_new_material;

pub use abdo::Abdo;
pub use ball_control::BallControl;
pub use ball_shooter::BallShooter;
pub use click_counter::ClickCounter;
pub use ecs_test::EcsTest;
pub use el_fathy::ElFathy;
pub use follow::Follow;
pub use light_finder::LightFinder;
pub use move_cube::MoveCube;
pub use movement::MoveMent;
pub use player_2d::Player2d;
pub use script::Script;
pub use shape_changer::ShapeChanger;
pub use test_new_material::TestNewMaterial;

use VOID::component::ComponentRegistry;

/// Add your scripts here. The editor and the built game both use this list.
pub fn register_all(registry: &mut ComponentRegistry) {
    registry.register::<BallControl>();
    registry.register::<BallShooter>();
    registry.register::<ClickCounter>();
    registry.register::<EcsTest>();
    registry.register::<ElFathy>();
    registry.register::<Follow>();
    registry.register::<LightFinder>();
    registry.register::<MoveCube>();
    registry.register::<MoveMent>();
    registry.register::<Player2d>();
    registry.register::<Script>();
    registry.register::<ShapeChanger>();
    registry.register::<TestNewMaterial>();
    registry.register::<Abdo>();
}

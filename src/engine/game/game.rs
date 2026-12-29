use std::path::Path;

use glam::Vec2;
use imgui::Ui;

use super::GameConfig;
use crate::assets::AssetLibrary;
use crate::component::ComponentRegistry;
use crate::context::GameRequest;
use crate::csharp;
use crate::ecs::Scene;
use crate::graphics_card::GraphicsCard;
use crate::render::enable_depth_test;
use crate::scene_file::SceneData;
use crate::scripting::run_scene;
use crate::ui::{Layer, PlayerView, View};
use crate::view::{GameView, TextureViews};
use crate::{EngineContext, EngineError};

/// Runs the scenes of a finished game.
pub struct Game {
    config: GameConfig,
    scene: Scene,
    registry: ComponentRegistry,
    assets: AssetLibrary,
    player: PlayerView,
    view: GameView,
    textures: TextureViews,
}

impl Game {
    pub fn new(
        ctx: &mut EngineContext,
        mut config: GameConfig,
        registry: ComponentRegistry,
    ) -> Result<Self, EngineError> {
        enable_depth_test();
        // the player can also choose it in Windows
        config.graphics.card = GraphicsCard::chosen();
        ctx.graphics = config.graphics.clone();
        let mut assets = AssetLibrary::new();
        assets.share_camera_pictures(&ctx.camera_pictures);
        for shader in assets.update_shaders(&mut ctx.shaders) {
            if let Some(error) = shader.error() {
                report!(Error, "{error}");
            }
        }
        assets.update_scripts(ctx.scripts.as_ref());
        if let Some(library) = csharp::game_library()
            && let Err(e) = ctx.scripts.load_library(&library)
        {
            report!(Error, "the scripts in C# can not run: {e}");
        }
        let scene = Scene::new(ctx);
        let first = config.scene.clone();
        let mut game = Self {
            config,
            scene,
            registry,
            assets,
            player: PlayerView::default(),
            view: GameView::default(),
            textures: TextureViews::default(),
        };
        game.load_scene(ctx, &first)?;
        game.player.start(&mut ctx.mouse, game.config.lock_mouse);
        Ok(game)
    }

    fn load_scene(&mut self, ctx: &EngineContext, key: &str) -> Result<(), EngineError> {
        let (data, _) = SceneData::load(&self.assets.path_of(key))?;
        data.apply(&mut self.scene, ctx, &self.registry, &mut self.assets);
        Ok(())
    }

    /// Keeps the graphics settings that the player chose for the next time.
    pub fn save_settings(&mut self, ctx: &EngineContext) {
        if self.config.graphics == ctx.graphics {
            return;
        }
        if self.config.graphics.card != ctx.graphics.card
            && let Err(e) = ctx.graphics.card.choose()
        {
            report!(Error, "the graphics card can not be chosen: {e}");
        }
        self.config.graphics = ctx.graphics.clone();
        if let Err(e) = self.config.save(Path::new(GameConfig::FILE)) {
            report!(Error, "{e}");
        }
    }

    pub fn render(&mut self, ctx: &mut EngineContext, ui: &Ui) {
        run_scene(&mut self.scene, ctx, &mut self.registry, &mut self.assets);
        self.textures.update(&mut self.scene, ctx);
        if self.view.draw(&mut self.scene, ctx, ctx.size()).is_some() {
            self.view.show(ctx);
        } else {
            self.scene.render(ctx, ctx.aspect_ratio());
        }
        let view = View {
            corner: Vec2::ZERO,
            size: Vec2::from(ui.io().display_size),
            layer: Layer::Background,
            hovered: true,
            focused: true,
            lock_mouse: self.config.lock_mouse,
        };
        self.player.draw(ui, &mut self.scene, ctx, &mut self.assets, view);
        match ctx.take_game_request() {
            Some(GameRequest::LoadScene(key)) => {
                // the old scene goes on when the new one is missing
                if let Err(e) = self.load_scene(ctx, &key) {
                    report!(Error, "{e}");
                }
            }
            Some(GameRequest::Quit) => ctx.exit(),
            None => {}
        }
    }
}

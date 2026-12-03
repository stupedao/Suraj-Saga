mod engine;
mod game;
mod story;
mod ui;

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, ElementState, StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::PhysicalKey;
use winit::window::{CursorGrabMode, WindowId};

use engine::audio::AudioEngine;
use engine::gl_context::GlWindowContext;
use engine::mesh::MeshLibrary;
use engine::renderer::Renderer;
use engine::text_ui::UiSystem;
use game::{Game, Mode};
use story::Chapter;

struct AppState {
    window: Option<GlWindowContext>,
    renderer: Option<Renderer>,
    mesh_library: Option<MeshLibrary>,
    ui: Option<UiSystem>,
    game: Option<Game>,
    audio: AudioEngine,
    last_frame: Instant,
    preview_chapter: Option<Chapter>,
    window_size: (u32, u32),
}

impl ApplicationHandler for AppState {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }

        let context = match GlWindowContext::create(
            event_loop,
            "Ganja Land Saga",
            self.window_size.0,
            self.window_size.1,
            true,
        ) {
            Ok(context) => context,
            Err(error) => {
                eprintln!("Failed to create window/GL context: {error}");
                event_loop.exit();
                return;
            }
        };

        let renderer = match Renderer::new(&context.gl, self.window_size.0, self.window_size.1) {
            Ok(renderer) => renderer,
            Err(error) => {
                eprintln!("Failed to initialize renderer: {error}");
                event_loop.exit();
                return;
            }
        };

        let mesh_library = match MeshLibrary::build(&context.gl) {
            Ok(library) => library,
            Err(error) => {
                eprintln!("Failed to build mesh library: {error}");
                event_loop.exit();
                return;
            }
        };

        let ui = match UiSystem::new(&context.gl) {
            Ok(ui) => ui,
            Err(error) => {
                eprintln!("Failed to initialize UI system: {error}");
                event_loop.exit();
                return;
            }
        };

        let game = match Game::new(
            context.gl.clone(),
            self.window_size.0,
            self.window_size.1,
            self.preview_chapter,
        ) {
            Ok(game) => game,
            Err(error) => {
                eprintln!("Failed to initialize game: {error}");
                event_loop.exit();
                return;
            }
        };

        self.window = Some(context);
        self.renderer = Some(renderer);
        self.mesh_library = Some(mesh_library);
        self.ui = Some(ui);
        self.game = Some(game);
        self.last_frame = Instant::now();
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        let Some(window) = self.window.as_ref() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.window_size = (size.width.max(1), size.height.max(1));
                if let Some(game) = self.game.as_mut() {
                    game.set_screen_size(size.width, size.height);
                }
                if let Some(renderer) = self.renderer.as_mut() {
                    renderer.resize(&window.gl, size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let Some(game) = self.game.as_mut() {
                    if let PhysicalKey::Code(code) = event.physical_key {
                        game.set_key(code, event.state, event.repeat);
                    }
                }
            }
            WindowEvent::MouseInput { state, button, .. } => {
                if let Some(game) = self.game.as_mut() {
                    game.set_mouse_button(button, state);
                }
            }
            WindowEvent::Focused(focused) => {
                if !focused {
                    if let Some(game) = self.game.as_mut() {
                        if game.mode == Mode::Playing {
                            game.mode = Mode::Paused;
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                self.draw_frame(event_loop);
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _device_id: winit::event::DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta } = event {
            if let Some(game) = self.game.as_mut() {
                if game.should_capture_cursor() {
                    game.add_mouse_delta(glam::Vec2::new(delta.0 as f32, delta.1 as f32));
                }
            }
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        let should_capture = self.game.as_ref().map_or(false, |game| game.should_capture_cursor());
        if let Some(window) = self.window.as_ref() {
            let _ = window.window.set_cursor_visible(!should_capture);
            if should_capture {
                let _ = window.window.set_cursor_grab(CursorGrabMode::Locked);
            } else {
                let _ = window.window.set_cursor_grab(CursorGrabMode::None);
            }
            window.window.request_redraw();
        }
    }
}

impl AppState {
    fn update_cursor_mode(&mut self, window: &winit::window::Window) {
        let Some(game) = self.game.as_ref() else {
            return;
        };
        let should_capture = game.should_capture_cursor();
        let _ = window.set_cursor_visible(!should_capture);
        if should_capture {
            let _ = window.set_cursor_grab(CursorGrabMode::Locked);
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
        }
    }

    fn draw_frame(&mut self, event_loop: &ActiveEventLoop) {
        let Some(window) = self.window.as_ref() else {
            return;
        };
        let Some(renderer) = self.renderer.as_mut() else {
            return;
        };
        let Some(mesh_library) = self.mesh_library.as_ref() else {
            return;
        };
        let Some(ui) = self.ui.as_mut() else {
            return;
        };
        let Some(game) = self.game.as_mut() else {
            return;
        };

        let dt = self.last_frame.elapsed().as_secs_f32().min(1.0 / 20.0);
        self.last_frame = Instant::now();
        game.update(dt, &mut self.audio);

        unsafe {
            gl_clear(&window.gl);
        }

        let scene = game.render_scene();
        renderer.render(&window.gl, mesh_library, &scene);

        ui.begin_frame();
        ui::draw_game_ui(game, ui);
        renderer.render_ui(&window.gl, ui);

        window.swap_buffers();

        if matches!(game.mode, Mode::Title) && game.title_index == 2 {
            event_loop.exit();
        }
    }
}

unsafe fn gl_clear(gl: &glow::Context) {
    use glow::HasContext;
    gl.clear_color(0.05, 0.05, 0.08, 1.0);
    gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
}

fn parse_args() -> Option<Chapter> {
    let args: Vec<String> = std::env::args().collect();
    for arg in args.iter().skip(1) {
        if let Some(value) = arg.strip_prefix("--preview=") {
            if let Some(chapter) = Chapter::from_preview(value) {
                return Some(chapter);
            }
        }
    }
    None
}

fn main() -> Result<(), winit::error::EventLoopError> {
    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let preview_chapter = parse_args();
    let mut app = AppState {
        window: None,
        renderer: None,
        mesh_library: None,
        ui: None,
        game: None,
        audio: AudioEngine::new(0.75, 0.9, false),
        last_frame: Instant::now(),
        preview_chapter,
        window_size: (1280, 720),
    };
    event_loop.run_app(&mut app)
}

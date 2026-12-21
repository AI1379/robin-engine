use std::{sync::Arc, time::Instant};

use anyhow::Result;
use robin_core::{Action, Story};
use winit::{
    application::ApplicationHandler,
    dpi::{LogicalSize, PhysicalPosition},
    event::{ElementState, MouseButton, WindowEvent},
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{CursorIcon, Window, WindowId},
};

use crate::{
    canvas::Canvas,
    playback::{Input, Playback},
    renderer::Renderer,
    ui,
};

pub fn run(story: &Story) -> Result<()> {
    let mut app = App {
        story,
        game: None,
        failure: None,
    };
    EventLoop::new()?.run_app(&mut app)?;
    match app.failure {
        Some(error) => Err(error),
        None => Ok(()),
    }
}

struct App<'a> {
    story: &'a Story,
    game: Option<Game<'a>>,
    failure: Option<anyhow::Error>,
}

struct Game<'a> {
    window: Arc<Window>,
    renderer: Renderer,
    canvas: Canvas,
    play: Playback<'a>,
    cursor: Option<PhysicalPosition<f64>>,
}

impl<'a> Game<'a> {
    fn open(event_loop: &ActiveEventLoop, story: &'a Story) -> Result<Self> {
        let (canvas, pixels) = Canvas::load(story, ui::UI_TEXT)?;
        ui::validate(&canvas, story)?;
        let attributes = Window::default_attributes()
            .with_title(format!("{}  |  Robin Engine", story.title()))
            .with_inner_size(LogicalSize::new(1280, 720))
            .with_min_inner_size(LogicalSize::new(640, 360));
        let window = Arc::new(event_loop.create_window(attributes)?);
        let renderer = pollster::block_on(Renderer::new(window.clone(), &pixels))?;
        window.request_redraw();
        Ok(Self {
            window,
            renderer,
            canvas,
            play: Playback::new(story, Instant::now()),
            cursor: None,
        })
    }

    fn pointer(&self) -> Option<[f32; 2]> {
        let pos = self.cursor?;
        self.renderer.viewport.logical(pos.x as f32, pos.y as f32)
    }

    fn hover(&self) -> Option<Input> {
        ui::hit_test(&self.play, self.pointer()?)
    }

    fn send(&mut self, input: Input) {
        self.play.input(input, Instant::now());
        self.window.request_redraw();
    }

    fn handle(
        &mut self,
        event_loop: &ActiveEventLoop,
        event: WindowEvent,
        title: &str,
    ) -> Result<()> {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                self.renderer.resize(size);
                self.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let old = self.hover();
                self.cursor = Some(position);
                if self.hover() != old {
                    self.window.request_redraw();
                }
            }
            WindowEvent::CursorLeft { .. } => {
                self.cursor = None;
                self.window.request_redraw();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button,
                ..
            } if self.pointer().is_some() => match button {
                MouseButton::Left => {
                    self.send(self.hover().unwrap_or(Input::Story(Action::Advance)))
                }
                MouseButton::Right => self.send(Input::Story(Action::Back)),
                _ => {}
            },
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                if let PhysicalKey::Code(key) = event.physical_key {
                    if key == KeyCode::Escape {
                        event_loop.exit();
                    } else if let Some(input) = key_input(key) {
                        self.send(input);
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let hover = self.hover();
                self.window.set_cursor(if hover.is_some() {
                    CursorIcon::Pointer
                } else {
                    CursorIcon::Default
                });
                ui::paint(&mut self.canvas, title, &self.play, hover);
                match self.renderer.draw(&self.canvas.vertices) {
                    Ok(()) => {}
                    Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                        self.renderer.resize(self.window.inner_size());
                        self.window.request_redraw();
                    }
                    Err(wgpu::SurfaceError::Timeout) => self.window.request_redraw(),
                    Err(err) => return Err(err.into()),
                }
            }
            _ => {}
        }
        Ok(())
    }
}

fn key_input(key: KeyCode) -> Option<Input> {
    use KeyCode::*;
    Some(Input::Story(match key {
        Space | Enter | ArrowRight => Action::Advance,
        Backspace | ArrowLeft => Action::Back,
        Digit1 | Numpad1 => Action::Choose(0),
        Digit2 | Numpad2 => Action::Choose(1),
        Digit3 | Numpad3 => Action::Choose(2),
        Digit4 | Numpad4 => Action::Choose(3),
        KeyR => Action::Restart,
        KeyH => return Some(Input::ToggleUi),
        _ => return None,
    }))
}

impl ApplicationHandler for App<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.game.is_none() {
            match Game::open(event_loop, self.story) {
                Ok(game) => self.game = Some(game),
                Err(err) => {
                    self.failure = Some(err);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(game) = &mut self.game
            && let Err(err) = game.handle(event_loop, event, self.story.title())
        {
            self.failure = Some(err);
            event_loop.exit();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(game) = &mut self.game {
            if game.play.tick(Instant::now()) {
                game.window.request_redraw();
            }
            event_loop.set_control_flow(
                game.play
                    .next_tick()
                    .map_or(ControlFlow::Wait, ControlFlow::WaitUntil),
            );
        }
    }
}

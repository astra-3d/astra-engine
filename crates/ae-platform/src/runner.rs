//! The main window and the event loop.

use std::sync::Arc;
use std::time::{Duration, Instant};

use ae_app::{App, AppExit, Gem, GemInfo, gem_info};
use ae_core::log;
use ae_ecs::prelude::*;
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{
    DeviceEvent, DeviceId, ElementState, Ime, KeyEvent, MouseScrollDelta, WindowEvent,
};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, ModifiersState, NamedKey, PhysicalKey};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::gamepad::Gamepads;
use crate::pace::Pace;
use crate::{Input, Stride, Typed};

/// Opens the main window, collects [`Input`], and runs frames.
///
/// The environment variable `AE_EXIT_AFTER_FRAMES` ends the application after that many
/// frames, for smoke tests and measurements.
#[derive(Clone, Debug)]
pub struct WindowGem {
    /// The title of the window.
    pub title: String,
    /// Width and height in logical pixels.
    pub size: [u32; 2],
}

impl Default for WindowGem {
    fn default() -> Self {
        Self {
            title: "Astra Engine".into(),
            size: [1280, 720],
        }
    }
}

impl Gem for WindowGem {
    fn info(&self) -> GemInfo {
        gem_info!()
    }

    fn build(&self, app: &mut App) {
        let options = self.clone();
        app.init_resource::<Input>()
            .set_runner(move |app| run(app, options));
    }
}

/// The main window. Present once it is open, which is before the first frame.
#[derive(Resource, Debug)]
pub struct MainWindow {
    window: Arc<Window>,
    size: [u32; 2],
    presented: bool,
    presented_frames: u64,
}

impl MainWindow {
    /// The window itself, to create a surface for it.
    pub fn handle(&self) -> &Arc<Window> {
        &self.window
    }

    /// Width and height in physical pixels. Both are 0 while it is minimised.
    pub fn size(&self) -> [u32; 2] {
        self.size
    }

    /// How many frames were handed to the screen so far.
    pub fn presented_frames(&self) -> u64 {
        self.presented_frames
    }

    /// Tells that this frame was handed to the screen, which paces the loop. In frames
    /// without it, such as when the window is hidden, the loop waits by itself.
    pub fn mark_presented(&mut self) {
        self.presented = true;
        self.presented_frames += 1;
    }
}

/// Time per frame while nothing is presented.
const UNPACED_FRAME: Duration = Duration::from_millis(16);

struct Handler<'a> {
    app: &'a mut App,
    options: WindowGem,
    gamepads: Gamepads,
    has_focus: bool,
    modifiers: ModifiersState,
    /// Where the window was told that somebody writes.
    typing: Option<[f32; 4]>,
    before: Option<Instant>,
    pace: Pace,
    frames_left: u64,
    exit: AppExit,
}

fn run(app: &mut App, options: WindowGem) -> AppExit {
    let frames_left = match std::env::var("AE_EXIT_AFTER_FRAMES").map(|v| v.parse()) {
        Err(_) => u64::MAX,
        Ok(Ok(frames)) => frames,
        Ok(Err(_)) => {
            eprintln!("AE_EXIT_AFTER_FRAMES is not a number");
            return AppExit::ERROR;
        }
    };
    let event_loop = match EventLoop::new() {
        Ok(event_loop) => event_loop,
        Err(error) => {
            eprintln!("error: no window system: {error}");
            return AppExit::ERROR;
        }
    };
    let mut handler = Handler {
        app,
        options,
        gamepads: Gamepads::new(),
        has_focus: true,
        modifiers: ModifiersState::empty(),
        typing: None,
        before: None,
        pace: Pace::default(),
        frames_left,
        exit: AppExit::Success,
    };
    if let Err(error) = event_loop.run_app(&mut handler) {
        eprintln!("error: the event loop failed: {error}");
        return AppExit::ERROR;
    }
    handler.exit
}

impl Handler<'_> {
    fn end(&mut self, event_loop: &ActiveEventLoop, exit: AppExit) {
        self.exit = exit;
        event_loop.exit();
    }

    fn input(&mut self) -> Mut<'_, Input> {
        self.app.world_mut().resource_mut::<Input>()
    }

    /// Does what the game wants with the pointer, as long as the window is in front.
    fn lock_pointer(&mut self) {
        let input = self.app.world().resource::<Input>();
        let locked = input.wants_pointer_lock() && self.has_focus;
        if locked == input.is_pointer_locked() {
            return;
        }
        let window = &self.app.world().resource::<MainWindow>().window;
        let done = if locked {
            // Not every system can hold it still, and then it stays in the window.
            let grab = window.set_cursor_grab(CursorGrabMode::Locked);
            grab.or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined))
        } else {
            window.set_cursor_grab(CursorGrabMode::None)
        };
        if let Err(error) = done {
            log::warn!("the pointer cannot be held: {error}");
        }
        window.set_cursor_visible(!locked);
        self.input().set_pointer_locked(locked);
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) {
        if self.frames_left == 0 {
            return self.end(event_loop, AppExit::Success);
        }
        self.frames_left -= 1;
        let size = self.app.world().resource::<MainWindow>().size;
        let mut input = self.app.world_mut().resource_mut::<Input>();
        self.gamepads.update(&mut input, self.has_focus);
        input.set_view_size(size);
        let now = Instant::now();
        let elapsed = self.before.replace(now).map_or(Duration::ZERO, |b| now - b);
        let exit = self.app.frame(self.pace.step(elapsed));
        let typing = self.input().typing();
        self.input().end_frame();
        self.lock_pointer();
        if typing != self.typing {
            let window = &self.app.world().resource::<MainWindow>().window;
            if typing.is_some() != self.typing.is_some() {
                window.set_ime_allowed(typing.is_some());
            }
            if let Some([x, y, width, height]) = typing {
                let corner = PhysicalPosition::new(x, y);
                window.set_ime_cursor_area(corner, PhysicalSize::new(width, height));
            }
            self.typing = typing;
        }
        if let Some(exit) = exit {
            return self.end(event_loop, exit);
        }
        let mut window = self.app.world_mut().resource_mut::<MainWindow>();
        if std::mem::take(&mut window.presented) {
            event_loop.set_control_flow(ControlFlow::Poll);
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(now + UNPACED_FRAME));
        }
    }
}

impl ApplicationHandler for Handler<'_> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.app.world().contains_resource::<MainWindow>() {
            return;
        }
        let [width, height] = self.options.size;
        let attributes = Window::default_attributes()
            .with_title(&self.options.title)
            .with_inner_size(LogicalSize::new(width, height));
        match event_loop.create_window(attributes) {
            Ok(window) => {
                let size = window.inner_size().into();
                log::info!(?size, scale = window.scale_factor(), "window opened");
                self.app.insert_resource(MainWindow {
                    window: Arc::new(window),
                    size,
                    presented: false,
                    presented_frames: 0,
                });
            }
            Err(error) => {
                eprintln!("error: could not open a window: {error}");
                self.end(event_loop, AppExit::ERROR);
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => self.end(event_loop, AppExit::Success),
            WindowEvent::Resized(size) => {
                let world = self.app.world_mut();
                world.resource_mut::<MainWindow>().size = size.into();
            }
            WindowEvent::Focused(has_focus) => {
                self.has_focus = has_focus;
                self.input().set_focus(has_focus);
                if !has_focus {
                    self.input().release_all();
                    self.lock_pointer();
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(key) = event.physical_key
                    && let Some(key) = crate::key::key(key)
                {
                    self.input()
                        .set_key(key, event.state == ElementState::Pressed);
                }
                if event.state == ElementState::Pressed
                    && let Some(typed) = typed(&event, self.modifiers)
                {
                    self.input().add_typed(typed);
                }
            }
            WindowEvent::ModifiersChanged(modifiers) => self.modifiers = modifiers.state(),
            WindowEvent::Ime(ime) => {
                let typed = match ime {
                    Ime::Commit(text) => Typed::Text(text),
                    Ime::Preedit(text, at) => Typed::Composing(text, at.map(|(_, end)| end)),
                    Ime::Disabled => Typed::Composing(String::new(), None),
                    Ime::Enabled => return,
                };
                self.input().add_typed(typed);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.input()
                    .set_button(crate::key::button(button), state == ElementState::Pressed);
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.input()
                    .set_pointer(Some([position.x as f32, position.y as f32]));
            }
            WindowEvent::CursorLeft { .. } => self.input().set_pointer(None),
            WindowEvent::MouseWheel { delta, .. } => {
                let lines = match delta {
                    MouseScrollDelta::LineDelta(x, y) => [x, y],
                    // About the height of a line of text, as browsers assume.
                    MouseScrollDelta::PixelDelta(p) => [p.x as f32 / 16.0, p.y as f32 / 16.0],
                };
                self.input().add_scroll(lines);
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (x, y) } = event {
            self.input().add_motion([x as f32, y as f32]);
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        // An event can wake the loop before an unpaced frame is due.
        if let ControlFlow::WaitUntil(due) = event_loop.control_flow()
            && Instant::now() < due
        {
            return;
        }
        if !event_loop.exiting() && self.app.world().contains_resource::<MainWindow>() {
            self.frame(event_loop);
        }
    }
}

/// What a pressed key means for a text.
fn typed(event: &KeyEvent, held: ModifiersState) -> Option<Typed> {
    let is_mac = cfg!(target_os = "macos");
    let shift = held.shift_key();
    let command = if is_mac {
        held.super_key()
    } else {
        held.control_key() && !held.alt_key()
    };
    if let Key::Named(_) = event.logical_key
        && let PhysicalKey::Code(key) = event.physical_key
        && !matches!(event.logical_key, Key::Named(NamedKey::Space))
    {
        let stride = match (is_mac, command, held.alt_key()) {
            (true, true, _) => Stride::Line,
            (true, _, true) | (false, true, _) => Stride::Word,
            _ => Stride::Letter,
        };
        // Holding these does nothing more.
        let is_once = matches!(
            event.logical_key,
            Key::Named(NamedKey::Enter | NamedKey::Escape | NamedKey::Tab)
        );
        let key = crate::key::key(key)?;
        return (!is_once || !event.repeat).then_some(Typed::Key { key, shift, stride });
    }
    if command {
        let Key::Character(letter) = &event.logical_key else {
            return None;
        };
        let letter = letter.chars().next()?.to_ascii_lowercase();
        return Some(Typed::Shortcut(letter, shift));
    }
    let text = event.text.as_ref()?;
    let is_text = !text.is_empty() && !text.chars().any(char::is_control);
    is_text.then(|| Typed::Text(text.to_string()))
}

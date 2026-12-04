#![windows_subsystem = "windows"]

use std::{fs, io, path::Path};

use tao::{
    dpi::LogicalSize,
    event::{ElementState, Event, WindowEvent},
    event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy},
    keyboard::KeyCode,
    window::{Fullscreen, Window, WindowBuilder},
};
use webview2_com::{
    AcceleratorKeyPressedEventHandler,
    Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN, COREWEBVIEW2_PHYSICAL_KEY_STATUS,
    },
};
use wry::{NewWindowResponse, WebContext, WebView, WebViewBuilder, WebViewExtWindows};

#[derive(Clone, Copy)]
enum WindowMode {
    Windowed,
    Maximized,
    Fullscreen,
}

struct WindowState {
    mode: WindowMode,
    size: LogicalSize<u32>,
}

impl WindowState {
    fn load(directory: &Path) -> Option<Self> {
        let text = fs::read_to_string(directory.join("window-state.txt")).ok()?;
        let mut fields = text.split_whitespace();
        let mode = match fields.next()? {
            "windowed" => WindowMode::Windowed,
            "maximized" => WindowMode::Maximized,
            "fullscreen" => WindowMode::Fullscreen,
            _ => return None,
        };
        let width = fields.next()?.parse::<u32>().ok()?;
        let height = fields.next()?.parse::<u32>().ok()?;

        if width == 0 || height == 0 {
            return None;
        }

        Some(Self {
            mode,
            size: LogicalSize::new(width, height),
        })
    }

    fn update(&mut self, window: &Window) {
        if window.is_minimized() {
            return;
        }

        self.mode = if window.fullscreen().is_some() {
            WindowMode::Fullscreen
        } else if window.is_maximized() {
            WindowMode::Maximized
        } else {
            self.size = window.inner_size().to_logical(window.scale_factor());
            WindowMode::Windowed
        }
    }

    fn save(&self, directory: &Path) -> io::Result<()> {
        fs::create_dir_all(directory)?;
        let mode = match self.mode {
            WindowMode::Windowed => "windowed",
            WindowMode::Maximized => "maximized",
            WindowMode::Fullscreen => "fullscreen",
        };

        let data = format!("{mode} {} {}\n", self.size.width, self.size.height);
        let temporary = directory.join(format!("window-state-{}.tmp", std::process::id()));
        fs::write(&temporary, data)?;
        fs::rename(temporary, directory.join("window-state.txt"))
    }
}

enum AppEvent {
    ToggleFullscreen,
}

fn register_fullscreen_shortcut(
    webview: &WebView,
    proxy: EventLoopProxy<AppEvent>,
) -> Result<(), Box<dyn std::error::Error>> {
    const VK_F11: u32 = 0x7A;

    let handler = AcceleratorKeyPressedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else {
            return Ok(());
        };

        // Let Tao change the window after the WebView2 callback returns.
        unsafe {
            let mut key = 0;
            args.VirtualKey(&mut key)?;
            if key == VK_F11 {
                let mut kind = COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;
                let mut status = COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();
                args.KeyEventKind(&mut kind)?;
                args.PhysicalKeyStatus(&mut status)?;
                args.SetHandled(true)?;

                if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && !status.WasKeyDown.as_bool() {
                    let _ = proxy.send_event(AppEvent::ToggleFullscreen);
                }
            }
        }

        Ok(())
    }));

    let mut token = 0;
    unsafe {
        webview
            .controller()
            .add_AcceleratorKeyPressed(&handler, &mut token)?;
    }

    Ok(())
}

fn toggle_fullscreen(window: &Window) {
    if window.fullscreen().is_some() {
        window.set_fullscreen(None);
    } else {
        window.set_fullscreen(Some(Fullscreen::Borderless(None)));
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let state_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join(".ferrum-data");
    let mut state = WindowState::load(&state_dir).unwrap_or(WindowState {
        mode: WindowMode::Maximized,
        size: LogicalSize::new(1100, 720),
    });

    let event_loop = EventLoopBuilder::<AppEvent>::with_user_event().build();
    let builder = WindowBuilder::new()
        .with_title("Ferrum")
        .with_inner_size(state.size);
    let window = match state.mode {
        WindowMode::Fullscreen => builder.with_fullscreen(Some(Fullscreen::Borderless(None))),
        WindowMode::Maximized => builder.with_maximized(true),
        WindowMode::Windowed => builder,
    }
    .build(&event_loop)?;

    let profile_dir = std::env::current_dir()?.join("target/ferrum-profile");
    let mut web_context = WebContext::new(Some(profile_dir));
    let webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url("https://google.com")
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build(&window)?;

    register_fullscreen_shortcut(&webview, event_loop.create_proxy())?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        match event {
            Event::UserEvent(AppEvent::ToggleFullscreen) => toggle_fullscreen(&window),
            Event::WindowEvent { event, .. } => match event {
                WindowEvent::KeyboardInput { event, .. }
                    if event.physical_key == KeyCode::F11
                        && event.state == ElementState::Pressed
                        && !event.repeat =>
                {
                    toggle_fullscreen(&window);
                }
                WindowEvent::Resized(_) => state.update(&window),
                WindowEvent::CloseRequested => {
                    state.update(&window);
                    if let Err(error) = state.save(&state_dir) {
                        eprintln!("Could not save window state: {error}");
                    }
                    *control_flow = ControlFlow::Exit;
                }
                _ => {}
            },
            _ => {}
        }
    })
}

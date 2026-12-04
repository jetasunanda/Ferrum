use tao::{
    event::{Event, WindowEvent},
    event_loop::{ControlFlow, EventLoop},
    window::WindowBuilder,
};
use wry::{NewWindowResponse, WebContext, WebViewBuilder};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let event_loop = EventLoop::new();
    let window = WindowBuilder::new()
        .with_title("Ferrum")
        .build(&event_loop)?;

    let profile_dir = std::env::current_dir()?.join("target/ferrum-profile");
    let mut web_context = WebContext::new(Some(profile_dir));
    let _webview = WebViewBuilder::new_with_web_context(&mut web_context)
        .with_url("https://google.com")
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .build(&window)?;

    event_loop.run(move |event, _, control_flow| {
        *control_flow = ControlFlow::Wait;

        if let Event::WindowEvent {
            event: WindowEvent::CloseRequested,
            ..
        } = event
        {
            *control_flow = ControlFlow::Exit;
        }
    })
}

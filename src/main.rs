use image::GenericImageView;
use pixels::{Pixels, SurfaceTexture};
use std::sync::Arc;
use winit::event::{Event, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ControlFlow, EventLoop};
use winit::window::WindowBuilder;

fn main() {
    const MAX_WIN_W: u32 = 1600;
    const MAX_WIN_H: u32 = 1600;

    let file_path = match std::env::args().nth(1) {
        Some(path) => path,
        None => {
            println!("usage: imgv <path-to-image>");
            return;
        }
    };

    let img = image::open(&file_path).expect("failed to open image");
    let (iw, ih) = img.dimensions();
    let rgba = img.to_rgba8();
    let (mut display_w, mut display_h) = scale_down(iw, ih, MAX_WIN_W, MAX_WIN_H);
    let mut scale: f32 = 1.0;
    let mut offset_x = ((display_w as i32 - iw as i32) / 2) as f32;
    let mut offset_y = ((display_h as i32 - ih as i32) / 2) as f32;
    let mut mouse_x = 0.0;
    let mut mouse_y = 0.0;
    let mut is_panning = false;
    let mut last_mouse_pos: (f32, f32) = (0.0, 0.0);

    let event_loop = EventLoop::new().unwrap();
    let primary_monitor = event_loop.primary_monitor().expect("no monitor found");
    let size = primary_monitor.size();

    // have to make it an arc because i dont know how to make the borrow checker happy in the match case
    let window = Arc::new(
        WindowBuilder::new()
            .with_title(file_path.as_str())
            .with_inner_size(winit::dpi::LogicalSize::new(display_w, display_h))
            .with_theme(Some(winit::window::Theme::Dark))
            .with_position(winit::dpi::LogicalPosition::new(
                (size.width - display_w) / 2,
                (size.height - display_h) / 2,
            ))
            .build(&event_loop)
            .unwrap(),
    );

    let surface = SurfaceTexture::new(display_w, display_h, Arc::clone(&window));
    let mut pixels = Pixels::new(display_w, display_h, surface).unwrap();

    println!("{} x {}", iw, ih);
    println!("{} x {}", display_w, display_h);

    event_loop
        .run(move |event, elwt| {
            elwt.set_control_flow(ControlFlow::Wait);
            match event {
                // QUIT
                Event::WindowEvent {
                    event: WindowEvent::CloseRequested,
                    ..
                } => {
                    elwt.exit();
                }
                // REDRAW
                Event::WindowEvent {
                    event: WindowEvent::RedrawRequested,
                    ..
                } => {
                    let frame = pixels.frame_mut();
                    render(
                        frame, display_w, display_h, &rgba, scale, offset_x, offset_y,
                    );
                    pixels.render().unwrap();
                }
                Event::WindowEvent {
                    event: WindowEvent::MouseWheel { delta, .. },
                    ..
                } => {
                    // ZOOMING
                    let scroll = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y,
                        MouseScrollDelta::PixelDelta(pos) => pos.y as f32 / 20.0,
                    };
                    // calculate coordinates at mouse before zoom
                    let img_mouse_x = (mouse_x - offset_x) / scale;
                    let img_mouse_y = (mouse_y - offset_y) / scale;

                    scale *= 1.2_f32.powf(scroll); // adjust this for zoom speed
                    scale = scale.clamp(0.05, 50.0);

                    let scaled_w = iw as f32 * scale;
                    let scaled_h = ih as f32 * scale;

                    // does image fit in window ?
                    let use_center_zoom =
                        scaled_w <= display_w as f32 || scaled_h <= display_h as f32;

                    if use_center_zoom {
                        // zooming on center because image is smaller than window
                        offset_x = (display_w as f32 - scaled_w) / 2.0;
                        offset_y = (display_h as f32 - scaled_h) / 2.0;
                    } else {
                        // zooming on mouse
                        offset_x = mouse_x - img_mouse_x * scale;
                        offset_y = mouse_y - img_mouse_y * scale;

                        // clamp 
                        if scaled_w > display_w as f32 {
                            let max_offset_x = 0.0;
                            let min_offset_x = display_w as f32 - scaled_w;
                            offset_x = offset_x.clamp(min_offset_x, max_offset_x);
                        } else {
							// pan
                            offset_x = (display_w as f32 - scaled_w) / 2.0;
                        }

                        if scaled_h > display_h as f32 {
                            let max_offset_y = 0.0;
                            let min_offset_y = display_h as f32 - scaled_h;
                            offset_y = offset_y.clamp(min_offset_y, max_offset_y);
                        } else {
							// pan
                            offset_y = (display_h as f32 - scaled_h) / 2.0;
                        }
                    }
                    window.request_redraw();
                }
                // ZOOMING ON MOUSE
                Event::WindowEvent {
                    event: WindowEvent::CursorMoved { position, .. },
                    ..
                } => {
                    let new_pos = (position.x as f32, position.y as f32);
                    mouse_x = new_pos.0;
                    mouse_y = new_pos.1;

                    let scaled_w = iw as f32 * scale;
                    let scaled_h = ih as f32 * scale;

                    if is_panning && (scaled_w > display_w as f32 || scaled_h > display_h as f32) {
                        let dx = new_pos.0 - last_mouse_pos.0;
                        let dy = new_pos.1 - last_mouse_pos.1;

                        offset_x += dx;
                        offset_y += dy;
                        last_mouse_pos = new_pos;

                        // clamp after panning
                        if iw as f32 * scale > display_w as f32 {
                            offset_x = offset_x.clamp(display_w as f32 - iw as f32 * scale, 0.0);
                        } else {
                            offset_x = (display_w as f32 - iw as f32 * scale) / 2.0;
                        }

                        if ih as f32 * scale > display_h as f32 {
                            offset_y = offset_y.clamp(display_h as f32 - ih as f32 * scale, 0.0);
                        } else {
                            offset_y = (display_h as f32 - ih as f32 * scale) / 2.0;
                        }

                        window.request_redraw();
                    } else {
                        last_mouse_pos = new_pos;
                    }
                }
                // PANNING
                Event::WindowEvent {
                    event: WindowEvent::MouseInput { state, button, .. },
                    ..
                } => {
                    use winit::event::{ElementState, MouseButton};

                    if button == MouseButton::Left {
                        match state {
                            ElementState::Pressed => {
                                is_panning = true;
                                last_mouse_pos = (mouse_x, mouse_y);
                            }
                            ElementState::Released => {
                                is_panning = false;
                            }
                        }
                    }
                }
				// RESIZING
                Event::WindowEvent {
                    event: WindowEvent::Resized(new_size),
                    ..
                } => {
                    // compute deltas
                    let delta_w = new_size.width as f32 - display_w as f32;
                    let delta_h = new_size.height as f32 - display_h as f32;

                    // update window size
                    display_w = new_size.width;
                    display_h = new_size.height;

                    // shift offsets to keep image centered
                    offset_x += delta_w / 2.0;
                    offset_y += delta_h / 2.0;

                    // clamp after resize
                    let scaled_w = iw as f32 * scale;
                    let scaled_h = ih as f32 * scale;

                    if scaled_w > display_w as f32 {
                        offset_x = offset_x.clamp(display_w as f32 - scaled_w, 0.0);
                    } else {
                        offset_x = (display_w as f32 - scaled_w) / 2.0;
                    }

                    if scaled_h > display_h as f32 {
                        offset_y = offset_y.clamp(display_h as f32 - scaled_h, 0.0);
                    } else {
                        offset_y = (display_h as f32 - scaled_h) / 2.0;
                    }

                    pixels
                        .resize_surface(new_size.width, new_size.height)
                        .unwrap();
                    pixels
                        .resize_buffer(new_size.width, new_size.height)
                        .unwrap();
                    window.request_redraw();
                }
                _ => (),
            }
        })
        .unwrap();
}

fn render(
    frame: &mut [u8],
    win_w: u32,
    win_h: u32,
    image: &image::RgbaImage,
    scale: f32,
    offset_x: f32,
    offset_y: f32,
) {
    for y in 0..win_h {
        for x in 0..win_w {
            let img_x = ((x as f32 - offset_x) / scale) as i32;
            let img_y = ((y as f32 - offset_y) / scale) as i32;
            let pixel_idx = ((y * win_w + x) * 4) as usize;
            let pixel = &mut frame[pixel_idx..pixel_idx + 4];
            if img_x >= 0
                && img_y >= 0
                && img_x < image.width() as i32
                && img_y < image.height() as i32
            {
                let src = image.get_pixel(img_x as u32, img_y as u32);
                pixel.copy_from_slice(&src.0);
            } else {
                pixel.copy_from_slice(&[30, 30, 30, 255]);
            }
        }
    }
}

fn scale_down(iw: u32, ih: u32, max_w: u32, max_h: u32) -> (u32, u32) {
    if iw <= max_w && ih <= max_h {
        return (iw, ih);
    }
    let width_ratio = max_w as f64 / iw as f64;
    let height_ratio = max_h as f64 / ih as f64;
    let scale = width_ratio.min(height_ratio);
    (
        (iw as f64 * scale).floor() as u32,
        (ih as f64 * scale).floor() as u32,
    )
}

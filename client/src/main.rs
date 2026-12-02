use std::{path::Path, time::Duration};

use common::constants::{GAME_MAX_FPS, GAME_TICK_RATE, WINDOW_HEIGHT, WINDOW_WIDTH};
use piston_window::*;
use states::{login::Login, GameState, StateFactory};

use crate::{interface::load_icon, states::StateTransition};

mod chat;
mod entities;
mod import;
mod interface;
mod sprite;
mod states;
mod tasks;
mod ui;
mod world;

fn run_game() {
    // Create a Glutin window.
    let mut window: PistonWindow =
        match WindowSettings::new("rpg", [WINDOW_WIDTH as u32, WINDOW_HEIGHT as u32])
            .graphics_api(OpenGL::V4_5)
            .fullscreen(false)
            .exit_on_esc(false)
            .resizable(true)
            .build()
        {
            Ok(window) => window,
            Err(window_error) => {
                println!("Fail to create Glutin Window: {}", window_error);
                std::process::exit(2);
            }
        };

    window.set_ups(GAME_TICK_RATE.into());
    window.set_max_fps(GAME_MAX_FPS.into());
    window
        .window
        .ctx
        .window()
        .set_window_icon(Some(load_icon(Path::new("assets/interface/logo.png"))));

    let mut state: Box<dyn GameState> = StateFactory::<Login>::new(&mut window, None);

    while let Some(e) = window.next() {
        if let Some(args) = e.press_args() {
            state.key_press(&args);
        }

        if let Some(args) = e.release_args() {
            state.key_release(&args);
        }

        if let Some(args) = e.text_args() {
            state.text_input(&args);
        }

        if let Some(args) = e.mouse_cursor_args() {
            state.mouse_cursor_args(&args);
        }

        if let Some(args) = e.mouse_scroll_args() {
            state.mouse_scroll_args(&args);
        }

        if let Some(args) = e.resize_args() {
            state.resize_window(&args);
        }

        // Fixed update: at GAME_TICK_RATE per second
        if let Some(args) = e.update_args() {
            state.fixed_update(Duration::from_secs_f64(args.dt).as_millis());
        }

        // Rendering up to GAME_MAX_FPS FPS
        if let Some(args) = e.render_args() {
            state.update(Duration::from_secs_f64(args.ext_dt).as_millis());
            state.render(&e, &mut window);
            state.flush_fonts(&e, &mut window);
        }

        // Game State transition
        state = match state.state_update(&mut window) {
            StateTransition::Switch(new_state) => new_state,
        }
    }
}

fn main() {
    run_game();
}

use crate::tasks::connection::ConnectionTask;
use crate::ui::{font::Font, input_field::InputField};
use common::constants::*;
use piston_window::*;

use common::constants::{WINDOW_HEIGHT, WINDOW_WIDTH};

use super::loading::{Loading, LoadingNextState};
use crate::states::{GameState, StateFactory, StateTransition};

pub struct Login {
    login: bool,
    pub font: Font,
    username: InputField,
    password: InputField,
    margin: Size,
    message: Option<String>,
    background: [f64; 4],
}

const FIELD_WIDTH: f64 = 300.0;
const FIELD_HEIGHT: f64 = 35.0;
const FIELD_RADIUS: f64 = 8.0;
const FIELD_FONT_SIZE: u32 = 20;
const TITLE: &str = "Login";
const TITLE_FONT_SIZE: u32 = 28;
const LOGIN_TITLE_POS: [f64; 2] = [WINDOW_WIDTH_CENTER as f64, WINDOW_HEIGHT as f64 / 2.5];
const USERNAME_POS: [f64; 2] = [
    LOGIN_TITLE_POS[0] - FIELD_WIDTH / 2.0,
    LOGIN_TITLE_POS[1] + 20.0,
];
const PASSWORD_POS: [f64; 2] = [USERNAME_POS[0], USERNAME_POS[1] + FIELD_HEIGHT + 10.0];
const MESSAGE_FONT_SIZE: u32 = 18;
const MESSAGE_POS: [f64; 2] = [
    PASSWORD_POS[0] + FIELD_WIDTH / 2.0,
    PASSWORD_POS[1] + FIELD_HEIGHT + 50.0,
];

impl Login {
    pub fn new(window: &mut PistonWindow, message: Option<String>) -> Self {
        Login {
            login: false,
            font: Font::new(TITLE_FONT_SIZE).load(window),
            username: InputField::new(USERNAME_POS, FIELD_FONT_SIZE, FIELD_WIDTH, window)
                .set_radius(FIELD_RADIUS)
                .set_height(FIELD_HEIGHT),
            password: InputField::new(PASSWORD_POS, FIELD_FONT_SIZE, FIELD_WIDTH, window)
                .set_radius(FIELD_RADIUS)
                .set_height(FIELD_HEIGHT)
                .masked(true),
            margin: Size {
                width: 0.0,
                height: 0.0,
            },
            message,
            background: [0.0, 0.0, WINDOW_WIDTH as f64, WINDOW_HEIGHT as f64],
        }
    }

    pub fn should_connect_user(&mut self) -> bool {
        if self.username.get_content().is_empty() || self.password.get_content().is_empty() {
            self.message = Some(String::from("Please, enter login and password to connect."));
            return false;
        }
        true
    }
}

impl GameState for Login {
    fn state_update(self: Box<Self>, window: &mut PistonWindow) -> StateTransition {
        let next_state = match self.login {
            false => self,
            true => StateFactory::<Loading>::new(
                window,
                LoadingNextState::Game,
                Box::new(ConnectionTask::new(
                    self.username.get_content(),
                    self.password.get_content(),
                )),
            ),
        };

        StateTransition::Switch(next_state)
    }

    fn render(&mut self, evnt: &Event, window: &mut PistonWindow) {
        window.draw_2d(evnt, |_ctx, gl, _device| {
            clear(color::BLACK, gl);

            let rect = Rectangle::new([1.0; 4]).color(color::hex("2d2d2d"));
            let mut final_position = self.background;
            final_position[0] += self.margin.width;
            final_position[1] += self.margin.height;
            rect.draw(final_position, &_ctx.draw_state, _ctx.transform, gl);
        });

        self.font
            .set_size(TITLE_FONT_SIZE)
            .set_color(color::WHITE)
            .render_centered(
                TITLE,
                evnt,
                window,
                [LOGIN_TITLE_POS[0], LOGIN_TITLE_POS[1]],
                &self.margin,
            );

        if let Some(message) = &self.message {
            self.font
                .set_size(MESSAGE_FONT_SIZE)
                .set_color(color::YELLOW)
                .render_centered(
                    message,
                    evnt,
                    window,
                    [MESSAGE_POS[0], MESSAGE_POS[1]],
                    &self.margin,
                );
        }

        self.username.render(evnt, window);
        self.password.render(evnt, window);
    }

    fn update(&mut self, delta_ts: u128) {
        self.username.update(delta_ts);
        self.password.update(delta_ts);
    }

    fn text_input(&mut self, args: &String) {
        self.username.text_input(args);
        self.password.text_input(args);
    }

    fn mouse_cursor_args(&mut self, args: &[f64; 2]) {
        self.username.mouse_cursor_args(args);
        self.password.mouse_cursor_args(args);
    }

    fn key_press(&mut self, args: &Button) {
        self.username.key_press(args);
        self.password.key_press(args);

        if let &Button::Keyboard(key) = args {
            match key {
                piston::Key::Tab => {
                    if self.username.is_focus() {
                        self.username.set_focus(false);
                        self.password.set_focus(true);
                    } else if self.password.is_focus() {
                        self.password.set_focus(false);
                        self.username.set_focus(true);
                    } else {
                        self.username.set_focus(true);
                    }
                }
                piston::Key::Return => self.login = self.should_connect_user(),
                _ => {}
            }
        }
    }

    fn resize_window(&mut self, args: &ResizeArgs) {
        let window_width = args.window_size[0];
        let window_height = args.window_size[1];
        println!("Client: Login: Resized: {window_width}x{window_height}");

        self.margin = self.handle_resize(
            Size {
                width: window_width,
                height: window_height,
            },
            WINDOW_WIDTH,
            WINDOW_HEIGHT,
        );

        self.username.resize(&self.margin);
        self.password.resize(&self.margin);
    }

    fn get_font(&mut self) -> Vec<&mut Font> {
        vec![&mut self.font, self.username.font(), self.password.font()]
    }
}

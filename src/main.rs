use csdiy_eocs::computer::{SCREEN_HEIGHT, SCREEN_WIDTH, Screen, ScreenWindow};
use font8x8::{BASIC_FONTS, UnicodeFonts};
use std::time::Duration;

fn main() -> Result<(), minifb::Error> {
    let mut screen = Screen::new();
    draw_text(&mut screen, "Welcome to Hack");

    let mut window = ScreenWindow::new()?;
    while window.is_open() {
        window.update(&screen)?;
        std::thread::sleep(Duration::from_millis(16));
    }

    Ok(())
}

fn draw_text(screen: &mut Screen, text: &str) {
    let scale = 3;
    let characters: Vec<char> = text.chars().collect();
    if characters.is_empty() {
        return;
    }

    let text_width = characters
        .iter()
        .map(|character| if *character == ' ' { 5 } else { 9 })
        .sum::<usize>()
        * scale
        - scale;
    let mut x = (SCREEN_WIDTH - text_width) / 2;
    let y = (SCREEN_HEIGHT - 8 * scale) / 2;

    for character in characters {
        if character == ' ' {
            x += 5 * scale;
            continue;
        }

        let glyph = BASIC_FONTS
            .get(character)
            .expect("welcome text must use characters supported by BASIC_FONTS");

        for (row, pixel_row) in glyph.iter().enumerate() {
            for column in 0..8 {
                if *pixel_row & (1u8 << column) != 0 {
                    for dy in 0..scale {
                        for dx in 0..scale {
                            screen.set_pixel(x + column * scale + dx, y + row * scale + dy, true);
                        }
                    }
                }
            }
        }

        x += 9 * scale;
    }
}

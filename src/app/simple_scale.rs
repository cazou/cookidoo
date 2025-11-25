use alloc::{boxed::Box, format};
use async_trait::async_trait;
use eg_seven_segment::{SevenSegmentStyle, SevenSegmentStyleBuilder};
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::{Point, Size},
    text::Text,
    Drawable,
};

use crate::cookidoo::{Cookidoo, CookidooEvent, EventListener};
use esp_println::println;

pub struct SimpleScale {
    style: SevenSegmentStyle<Rgb565>,
}

impl SimpleScale {
    pub fn new() -> SimpleScale {
        let style = SevenSegmentStyleBuilder::new()
            .digit_size(Size::new(45, 90)) // digits are 10x20 pixels
            .digit_spacing(5) // 5px spacing between digits
            .segment_width(8) // 5px wide segments
            .segment_color(Rgb565::GREEN) // active segments are green
            .inactive_segment_color(Rgb565::BLACK)
            .build();

        SimpleScale { style }
    }

    async fn set_weight(&mut self, weight: isize) {
        let weight_text = format!("{weight:5}");

        // left_pos = (320/2) - 5*(45+5)/2 = 45
        // bot_pos = (240/2) + 90/2 = 165

        let new_text = Text::new(&weight_text, Point::new(35, 165), self.style);
        Cookidoo::draw(new_text).await.unwrap();

        /*
        Text::new(
            "g",
            new_text.bounding_box().bottom_right().unwrap() + Point::new(5, 10),
            MonoTextStyle::new(&FONT_10X20, Rgb565::GREEN),
        )
        .draw(&mut display)
        .unwrap();
        */
    }

    fn start_tare_anim(&mut self) {}

    fn stop_tare_anim(&mut self) {}
}

#[async_trait]
impl EventListener for SimpleScale {
    async fn event_fired(&mut self, event: CookidooEvent) {
        match event {
            CookidooEvent::WeightUpdated(weight) => self.set_weight(weight).await,
            CookidooEvent::ButtonPressed(_id) => self.start_tare_anim(),
            CookidooEvent::ButtonReleased(_rid) | CookidooEvent::ButtonLongPressed(_rid) => {
                self.stop_tare_anim()
            }
        }
    }
}

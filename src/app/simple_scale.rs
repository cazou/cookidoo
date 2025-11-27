use alloc::{boxed::Box, format};
use async_trait::async_trait;
use eg_seven_segment::{SevenSegmentStyle, SevenSegmentStyleBuilder};
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Instant, Timer};
use embedded_graphics::{
    mono_font::{iso_8859_4::FONT_10X20, MonoTextStyle},
    pixelcolor::{Rgb565, RgbColor},
    prelude::{Angle, Dimensions, Point, Size},
    primitives::{Arc, PrimitiveStyle},
    text::Text,
};

use crate::cookidoo::{Cookidoo, CookidooEvent, EventListener};
use esp_println::println;

#[derive(Debug)]
struct TimerWidgetRequest {
    position: Point,
    diameter: u32,
    duration: Duration,
}

static CIRCLE_REQUESTS: Signal<CriticalSectionRawMutex, TimerWidgetRequest> = Signal::new();

pub struct SimpleScale {
    style: SevenSegmentStyle<Rgb565>,
    paused: bool,
}

// Currently supporting 1 timer at a time.
// Later, it would redraw all instances of all timers and keep their status.
#[embassy_executor::task]
async fn draw_circle_timer() {
    let style = PrimitiveStyle::with_stroke(Rgb565::GREEN, 2);
    let style_bg = PrimitiveStyle::with_stroke(Rgb565::BLACK, 2);

    loop {
        let request = CIRCLE_REQUESTS.wait().await;
        let step_time = request.duration / 360;
        let request_start = Instant::now();

        loop {
            let step_start = Instant::now();
            let global_spent_duration = step_start - request_start;

            let progress = (360 * global_spent_duration.as_micros()) / request.duration.as_micros();
            if progress >= 360 {
                break;
            }

            let arc = Arc::with_center(
                request.position,
                request.diameter,
                Angle::zero(),
                Angle::from_degrees(progress as f32),
            );
            Cookidoo::draw_styled(arc, &style).await.unwrap();

            let step_duration = Instant::now() - step_start;
            if step_time > step_duration {
                Timer::after(step_time - step_duration).await;
            }
        }

        let arc = Arc::with_center(
            request.position,
            request.diameter,
            Angle::zero(),
            Angle::from_degrees(360f32),
        );
        Cookidoo::draw_styled(arc, &style_bg).await.unwrap();
    }
}

impl SimpleScale {
    pub fn new(spawner: &Spawner) -> SimpleScale {
        let style = SevenSegmentStyleBuilder::new()
            .digit_size(Size::new(45, 90)) // digits are 10x20 pixels
            .digit_spacing(5) // 5px spacing between digits
            .segment_width(8) // 5px wide segments
            .segment_color(Rgb565::GREEN) // active segments are green
            .inactive_segment_color(Rgb565::BLACK)
            .build();

        spawner.spawn(draw_circle_timer()).unwrap();

        SimpleScale {
            style,
            paused: false,
        }
    }

    async fn set_weight(&mut self, weight: isize) {
        if self.paused {
            return;
        }

        let weight_text = format!("{weight:5}");

        // left_pos = (320/2) - 5*(45+5)/2 = 45
        // bot_pos = (240/2) + 90/2 = 165

        let new_text = Text::new(&weight_text, Point::new(35, 165), self.style);
        Cookidoo::draw(new_text).await.unwrap();

        let unit = Text::new(
            "g",
            new_text.bounding_box().bottom_right().unwrap() + Point::new(5, 10),
            MonoTextStyle::new(&FONT_10X20, Rgb565::GREEN),
        );
        Cookidoo::draw(unit).await.unwrap();
    }

    fn start_tare_anim(&mut self) {
        self.paused = true;
        CIRCLE_REQUESTS.signal(TimerWidgetRequest {
            position: Point { x: 160, y: 240 - 30 },
            diameter: 50,
            duration: Duration::from_millis(500),
        });
    }

    fn stop_tare_anim(&mut self) {
        self.paused = false;
    }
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

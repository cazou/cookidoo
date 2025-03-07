use embedded_graphics::{
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, StyledDrawable},
};
use esp_hal::analog::adc::RegisterAccess;
use esp_println::println;

use crate::battery::{Battery, BatteryState};

pub struct BatteryWidget<'a, ADC, C> {
    battery: Battery<'a, ADC, 36>,
    position: Point,
    /// The size of the battery
    size: Size,

    color: C,

    /// The color of low level.
    low_level_color: C,

    /// The color of critical level.
    critical_level_color: C,

    background_color: C,

    level: u8,
    state: BatteryState,

    level_delta: i8,
    redraw: bool,
}

impl<'a, ADC, C: PixelColor> BatteryWidget<'a, ADC, C>
where
    ADC: RegisterAccess,
{
    // TODO: battery will probably not be copyable, a reference should be managed or it should be moved here.
    // Battery could also be clonable, but then, a Rc<Adc> will be needed (or similar)
    pub fn new(
        mut battery: Battery<'a, ADC, 36>, // TODO: This might need to be just a Rc<Battery>, as other refs to the battery might be needed for other things, like shutting down on critical battery
        position: Point,
        size: Size,
        color: C,
        low_level_color: C,
        critical_level_color: C,
        background_color: C,
    ) -> BatteryWidget<'a, ADC, C> {
        let level = battery.current_level();
        let state = BatteryState::Unknown;
        BatteryWidget {
            battery,
            position,
            size,
            color,
            low_level_color,
            critical_level_color,
            background_color,
            level,
            state,
            level_delta: 0,
            redraw: true,
        }
    }

    /// Returns the fill color for the given battery state.
    pub(crate) fn state_color(&self) -> C {
        match self.state {
            BatteryState::Low => self.low_level_color,
            BatteryState::Critical => self.critical_level_color,
            _ => self.color,
        }
    }

    pub fn update(&mut self) -> u8 {
        let new_level = self.battery.current_level();
        self.level_delta = new_level as i8 - self.level as i8;
        /*if self.level_delta != 0 {
            println!(
                "level: {:03}, new_level: {new_level:03}, delta: {:03}",
                self.level, self.level_delta
            );
        }*/

        let new_state = self.battery.state();
        self.redraw = new_state != self.state;

        self.level = new_level;
        self.state = new_state;

        new_level
    }
}

impl<'a, ADC, C: PixelColor> Drawable for BatteryWidget<'a, ADC, C>
where
    ADC: RegisterAccess,
{
    type Color = C;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        /*
            draw a rectangle of the given size, minus ~1
             ##########
             ##########
             ##########

            Add a small rectangle
             ##########
            ###########
             ##########

            Clear the rest
             ##########
            ##      ###
             ##########
        */

        let color = self.state_color();
        let border_width = (self.size.height / 10).max(1);
        let nudge_size = Size::new(self.size.width / 20, self.size.height / 3);

        let capacity_width = self.size.width - border_width - nudge_size.width;
        let offset = border_width + nudge_size.width;

        if self.redraw {
            Rectangle::new(
                self.position + Point::new(self.size.width as i32 / 20, 0),
                self.size,
            )
            .draw_styled(&PrimitiveStyle::with_fill(color), target)?;

            Rectangle::new(
                self.position + Point::new(0, self.size.height as i32 / 3),
                nudge_size,
            )
            .draw_styled(&PrimitiveStyle::with_fill(color), target)?;

            Rectangle::new(
                self.position
                    + Point::new(
                        border_width as i32 + nudge_size.width as i32,
                        border_width as i32,
                    ),
                Size::new(
                    ((self.size.width - border_width - nudge_size.width)
                        * (100 - self.level) as u32)
                        / 100,
                    self.size.height - border_width * 2,
                ),
            )
            .draw_styled(&PrimitiveStyle::with_fill(self.background_color), target)?;
        } else if self.level_delta != 0 {
            // battery level changed
            
            let old_level = self.level as u32 - self.level_delta as u32;
            let old_offset = offset + (capacity_width * (100 - old_level) as u32) / 100;
            let new_offset = offset + (capacity_width * (100 - self.level) as u32) / 100;

            if old_offset != new_offset {
                let (width, start, new_color) = if self.level_delta < 0 {
                    (new_offset - old_offset, old_offset, self.background_color)
                } else {
                    (old_offset - new_offset, new_offset, color)
                };

                Rectangle::new(
                    self.position + Point::new(start as i32, border_width as i32),
                    Size::new(width, self.size.height - border_width * 2),
                )
                .draw_styled(&PrimitiveStyle::with_fill(new_color), target)?;
            }
        }

        Ok(())
    }
}

// A "Redrawable" or "Updatable" trait could be used to have a list of widget that can be refresh (here, it would reread the battery state/level from the battery reference and redraw the widget)
// Would be as simple as recalling draw()

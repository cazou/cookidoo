use alloc::boxed::Box;
use embedded_graphics::{
    mono_font::{iso_8859_5::FONT_10X20, MonoTextStyleBuilder},
    pixelcolor::{BinaryColor, Rgb565},
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, StyledDrawable},
    text::{Text, TextStyleBuilder},
};
use esp_println::println;
use u8g2_fonts::{fonts, types::{FontColor, HorizontalAlignment, VerticalPosition}, FontRenderer};

use crate::storage::Recipe;

pub struct RecipeListWidget<'a, C> {
    recipes: Box<&'a [Recipe]>,
    position: Point,
    /// The size of each digit.
    size: Size,

    color: C,
}

impl<'a, C: PixelColor> RecipeListWidget<'a, C> {
    // TODO: battery will probably not be copyable, a reference should be managed or it should be moved here.
    // Battery could also be clonable, but then, a Rc<Adc> will be needed (or similar)
    pub fn new(
        recipes: &'a [Recipe],
        position: Point,
        size: Size,
        color: C,
    ) -> RecipeListWidget<'a, C> {
        RecipeListWidget {
            recipes: Box::new(recipes),
            position,
            size,
            color,
        }
    }
}

impl<'a, C: PixelColor> Drawable for RecipeListWidget<'a, C> {
    type Color = C;
    type Output = ();

    fn draw<D>(&self, target: &mut D) -> Result<Self::Output, D::Error>
    where
        D: DrawTarget<Color = Self::Color>,
    {
        /*let style = MonoTextStyleBuilder::new().font(&FONT_10X20).text_color(self.color).build();
        let mut position = self.position;
        for r in self.recipes.iter() {
            let name = r.name();
            let text = Text::new(name.as_str(), position, style);
            text.draw(target)?;

            position = position + Point::new(0, FONT_10X20.character_size.height as i32);
            if position.y + FONT_10X20.character_size.height as i32 - self.position.y > self.size.height as i32 {
                break;
            }
        }*/

        let font = FontRenderer::new::<fonts::u8g2_font_9x15_t_symbols>();
        let mut position = self.position;
        for r in self.recipes.iter() {
            let name = r.name();
            let _result = font.render_aligned(
                name.as_str(),
                position,
                VerticalPosition::Baseline,
                HorizontalAlignment::Left,
                FontColor::Transparent(self.color),
                target,
            );
            
            position = position + Point::new(0, font.get_default_line_height() as i32);
            if position.y + FONT_10X20.character_size.height as i32 - self.position.y > self.size.height as i32 {
                break;
            }
        }



        Ok(())
    }
}

// A "Redrawable" or "Updatable" trait could be used to have a list of widget that can be refresh (here, it would reread the battery state/level from the battery reference and redraw the widget)
// Would be as simple as recalling draw()

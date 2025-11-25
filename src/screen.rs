use core::convert::Infallible;

use embedded_graphics::{
    mono_font::{ascii::FONT_10X20, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, StyledDrawable},
    text::Text,
};

use mipidsi::{
    interface::{SpiError, SpiInterface},
    models::ILI9341Rgb565,
    options::{Orientation, Rotation},
    Builder, Display,
};

use embedded_hal_bus::spi::{DeviceError, ExclusiveDevice, NoDelay};
use esp_hal::{
    delay::Delay,
    gpio::Output,
    peripherals::SPI2,
    spi::master::{Config, Spi},
    time::RateExtU32,
    Blocking,
};

use static_cell::StaticCell;

use crate::cookidoo::{CookidooEvent, EventListener};
use alloc::boxed::Box;
use async_trait::async_trait;

extern crate alloc;
use alloc::format;

static SPI_BUFFER: StaticCell<[u8; 512]> = StaticCell::new();

pub struct Screen {
    display: Display<
        SpiInterface<
            'static,
            ExclusiveDevice<Spi<'static, Blocking>, Output<'static>, NoDelay>,
            Output<'static>,
        >,
        ILI9341Rgb565,
        Output<'static>,
    >,
}

impl Screen {
    pub fn new(
        dc: Output<'static>,
        mut rst: Output<'static>,
        mut cs: Output<'static>,
        sck: Output<'static>,
        mosi: Output<'static>,
        spi2: SPI2,
    ) -> Self {
        rst.set_high();
        cs.set_high();

        let spi = Spi::new(spi2, Config::default().with_frequency(10_u32.MHz()))
            .unwrap()
            .with_sck(sck)
            .with_mosi(mosi);

        //let cs_output = Output::new(cs, Level::High);
        let spi_device = ExclusiveDevice::new_no_delay(spi, cs).unwrap();

        let x: &'static mut [u8; 512] = SPI_BUFFER.init([0; 512]);
        let di = SpiInterface::new(spi_device, dc, x);

        //let mut screen_power_n = Output::new(peripherals.GPIO15, Level::Low);
        //TODO: Manage power

        let mut delay = Delay::new();
        // Define the display from the display interface and initialize it
        let mut display = Builder::new(ILI9341Rgb565, di)
            .color_order(mipidsi::options::ColorOrder::Bgr)
            .orientation(
                Orientation::new()
                    .rotate(Rotation::Deg270)
                    .flip_horizontal(),
            )
            .reset_pin(rst)
            .init(&mut delay)
            .unwrap();

        // Make the display all black
        display.clear(Rgb565::BLACK).unwrap();

        Screen { display }
    }

    // FIXME: This is temporary. There should be an app that draws on the screen
    pub fn show_weight(&mut self, weight: isize) {
        let rect = Rectangle::new(Point::new(100, 80), Size::new(50, 40));
        rect.draw_styled(&PrimitiveStyle::with_fill(Rgb565::BLACK), &mut self.display)
            .unwrap();
        let text = format!("{weight:5} g");
        Text::new(
            &text,
            Point::new(100, 100),
            MonoTextStyle::new(&FONT_10X20, Rgb565::GREEN),
        )
        .draw(&mut self.display)
        .unwrap();
    }
}

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        self.display.size()
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = SpiError<DeviceError<esp_hal::spi::Error, Infallible>, Infallible>;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        self.display.draw_iter(pixels)
    }
}

#[async_trait]
impl EventListener for Screen {
    async fn event_fired(&mut self, event: CookidooEvent) {
        match event {
            CookidooEvent::WeightUpdated(weight) => self.show_weight(weight),
            _ => (),
        };
    }
}

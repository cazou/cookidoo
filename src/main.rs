#![no_std]
#![no_main]

mod battery;
mod battery_widget;

extern crate alloc;

use alloc::format;
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_backtrace as _;
use esp_hal::{
    analog::adc::{Adc, AdcConfig, Attenuation},
    delay::Delay,
    gpio::{Input, Level, Output, Pull},
    main,
    spi::master::{Config, Spi},
    time::RateExtU32,
};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, text::Text};

use esp_println::println;
use loadcell::{hx711, LoadCell};

use mipidsi::{
    interface::SpiInterface,
    options::{Orientation, Rotation},
    models::ILI9341Rgb565,
    Builder,
};

use core::mem::MaybeUninit;

use eg_seven_segment::SevenSegmentStyleBuilder;

use battery::Battery;
use battery_widget::BatteryWidget;

fn init_heap() {
    const HEAP_SIZE: usize = 32 * 1024;
    static mut HEAP: MaybeUninit<[u8; HEAP_SIZE]> = MaybeUninit::uninit();

    unsafe {
        esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
            &raw mut HEAP as *mut u8,
            HEAP_SIZE,
            esp_alloc::MemoryCapability::Internal.into(),
        ));
    }
}

#[main]
fn main() -> ! {
    init_heap();

    println!("Welcome to Cookidoo v0.1.0");
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // Define the delay struct, needed for the display driver
    let mut delay = Delay::new();

    // Define the Data/Command select pin as a digital output
    let dc = Output::new(peripherals.GPIO16, Level::Low);
    // Define the reset pin as digital outputs and make it high
    let mut rst = Output::new(peripherals.GPIO17, Level::Low);
    rst.set_high();

    // Define the SPI pins and create the SPI interface
    let sck = peripherals.GPIO18;
    let mosi = peripherals.GPIO19;
    let cs = peripherals.GPIO20;
    let spi = Spi::new(
        peripherals.SPI2,
        Config::default().with_frequency(10_u32.MHz()),
    )
    .unwrap()
    .with_sck(sck)
    .with_mosi(mosi);

    let cs_output = Output::new(cs, Level::High);
    let spi_device = ExclusiveDevice::new_no_delay(spi, cs_output).unwrap();

    let mut buffer = [0_u8; 512];

    // Define the display interface with no chip select
    let di = SpiInterface::new(spi_device, dc, &mut buffer);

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

    /*
     * Initialize load sensor.
     */
    let sck = Output::new(peripherals.GPIO32, Level::Low);
    let dt = Input::new(peripherals.GPIO35, Pull::None);
    let mut load_sensor = hx711::HX711::new(sck, dt, delay);

    // zero the readings
    load_sensor.tare(16);

    load_sensor.set_scale(1.0);

    let mut weight_text;

    let analog_pin = peripherals.GPIO36;
    let mut adc1_config = AdcConfig::new();
    let pin = adc1_config.enable_pin(analog_pin, Attenuation::_11dB);
    let adc1 = Adc::new(peripherals.ADC1, adc1_config);

    let mut battery_widget = BatteryWidget::new(
        Battery::new(adc1, pin),
        Point::new(10, 10),
        Size::new(24, 10),
        Rgb565::WHITE,
        Rgb565::CSS_ORANGE,
        Rgb565::RED,
        Rgb565::BLACK,
    );

    // TODO: Use GPIO 14 for:
    //  - power on (Wakeup from deepsleep) 
    //  - power off (Long press)
    //  - tare (short press)

    loop {
        let weight = if load_sensor.is_ready() {
            if let Ok(x) = load_sensor.read_scaled() {
                x as i32
            } else {
                8888
            }
        } else {
            8888
        };

        // Define a new style.
        let style = SevenSegmentStyleBuilder::new()
            .digit_size(Size::new(30, 60)) // digits are 10x20 pixels
            .digit_spacing(5) // 5px spacing between digits
            .segment_width(5) // 5px wide segments
            .segment_color(Rgb565::GREEN) // active segments are green
            .inactive_segment_color(Rgb565::BLACK)
            .build();

        // Use the style to draw text to a embedded-graphics `DrawTarget`.
        weight_text = format!("{weight:4}");
        let new_text = Text::new(&weight_text, Point::new(120, 120), style);
        new_text.draw(&mut display).unwrap();

        battery_widget.update();
        battery_widget.draw(&mut display).unwrap();

        delay.delay_millis(100);
    }
}

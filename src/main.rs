#![no_std]
#![no_main]

mod nfc;
mod storage;

use alloc::format;
use embedded_hal_bus::{spi::ExclusiveDevice, spi::RefCellDevice};
use esp_backtrace as _;
use esp_hal::{
    analog::adc::{Adc, AdcConfig, Attenuation},
    delay::Delay,
    gpio::{Input, InputPin, Level, Output, Pull},
    main,
    spi::{
        master::{Config, Spi},
        BitOrder, Mode,
    },
    time::RateExtU32,
    timer::Timer,
};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, text::Text};

use esp_println::println;
use loadcell::{hx711, LoadCell};
// Provides the parallel port and display interface builders
use mipidsi::{
    interface::SpiInterface,
    options::{Orientation, Rotation},
};

// Provides the Display builder
use mipidsi::{models::ILI9341Rgb565, Builder};
use nfc::MifareRequest;
use recipe_list_widget::RecipeListWidget;

extern crate alloc;
use core::{cell::RefCell, convert::Infallible, mem::MaybeUninit, time::Duration};

use eg_seven_segment::SevenSegmentStyleBuilder;

mod battery;
mod battery_widget;
mod recipe_list_widget;

use battery::Battery;
use battery_widget::BatteryWidget;

use pn532::{requests::SAMMode, spi::SPIInterface, CountDown, IntoDuration, Pn532, Request};

fn init_heap() {
    const HEAP_SIZE: usize = 32 * 1024;
    static mut HEAP: MaybeUninit<[u8; HEAP_SIZE]> = MaybeUninit::uninit();

    unsafe {
        esp_alloc::HEAP.add_region(esp_alloc::HeapRegion::new(
            HEAP.as_mut_ptr() as *mut u8,
            HEAP_SIZE,
            esp_alloc::MemoryCapability::Internal.into(),
        ));
    }
}

fn test_scale_main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();

    let sck = Output::new(peripherals.GPIO32, Level::Low);
    let dt = Input::new(peripherals.GPIO33, Pull::None);
    let mut load_sensor = hx711::HX711::new(sck, dt, delay);

    // zero the readings
    load_sensor.tare(16);

    load_sensor.set_scale(1.0);

    loop {
        if load_sensor.is_ready() {
            let reading = load_sensor.read_scaled();
            if let Ok(x) = reading {
                println!("Last Reading = {x:?}")
            } else {
                println!("Read error")
            }
        }
        delay.delay_millis(100);
    }
}

#[main]
fn test_nfc_main() -> ! {
    init_heap();
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();
    let timer = nfc::SysTimer::new();

    let mut pn532: Pn532<_, _, 32> = Pn532::new(
        nfc::SerialPortInterface::new(peripherals.UART1, peripherals.GPIO25, peripherals.GPIO26)
            .unwrap(),
        timer,
    );
    while let Err(e) = pn532.process(
        &Request::sam_configuration(SAMMode::Normal, false),
        0,
        500.ms(),
    ) {
        println!("Could not initialize PN532: {e:?}");
        delay.delay_millis(2000);
    }

    println!("PN532 initialized");

    match pn532.process(&Request::GET_FIRMWARE_VERSION, 4, 1000.ms()) {
        Ok(version) => println!("FW version found: v{}.{}", version[1], version[2]),
        Err(e) => println!("No version found ({e:?})"),
    }

    loop {
        match pn532.process(&Request::INLIST_ONE_ISO_A_TARGET, 10, 1000.ms()) {
            Ok(reply) => {
                let mut uid = [0u8; 4];
                uid.copy_from_slice(&reply[6..10]);

                println!("Detected card with UID: 0x{:08x}", u32::from_ne_bytes(uid));
                let mut page = 0;
                let key = [0xffu8; 6];
                
                loop {
                    let auth_result = pn532
                        .process(&MifareRequest::auth_page(page, &uid, &key), 1, 1000.ms())
                        .unwrap();
                    if auth_result[0] == 0x00 {
                        println!("Authenticated");
                    } else {
                        println!("Cannot authenticate");
                        break;
                    }

                    let result = pn532
                        .process(&Request::ntag_read(page), 17, 1000.ms())
                        .unwrap();
                    if result[0] == 0x00 {
                        println!("page {page}: {:?}", &result[1..16]);
                        page = page + 1;
                    } else {
                        break;
                    }
                }
            }
            Err(_) => {},
        }

        delay.delay_millis(100);
    }
}

fn test_display_batt_storage_main() -> ! {
    init_heap();
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // Define the delay struct, needed for the display driver
    let mut delay = Delay::new();

    // Define the Data/Command select pin as a digital output
    let dc = Output::new(peripherals.GPIO2, Level::Low);
    // Define the reset pin as digital outputs and make it high
    let mut rst = Output::new(peripherals.GPIO15, Level::Low);
    rst.set_high();

    // Define the SPI pins and create the SPI interface
    let sck = peripherals.GPIO14;
    let mosi = peripherals.GPIO12;
    let cs = peripherals.GPIO13;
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

    //let mut loops = -100;
    //let mut loops_text;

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

    let mut config = storage::Config::reset().unwrap();
    config.add_recipe("Soupe").unwrap();
    config.add_recipe("Crepes").unwrap();
    config.add_recipe("Brioches au chocolat").unwrap();
    config.add_recipe("Boulets à la Liègeoise").unwrap();
    config.add_recipe("!@#$%^&*()éèáàùôû").unwrap();
    let recipes = config.recipes().unwrap();

    let r_list_widget = RecipeListWidget::new(
        &recipes,
        Point::new(10, 30),
        Size::new(300, 200),
        Rgb565::WHITE,
    );
    r_list_widget.draw(&mut display).unwrap();

    loop {
        // Define a new style.
        /*let style = SevenSegmentStyleBuilder::new()
            .digit_size(Size::new(30, 60)) // digits are 10x20 pixels
            .digit_spacing(5) // 5px spacing between digits
            .segment_width(5) // 5px wide segments
            .segment_color(Rgb565::GREEN) // active segments are green
            .inactive_segment_color(Rgb565::BLACK)
            .build();

        // Use the style to draw text to a embedded-graphics `DrawTarget`.
        loops_text = format!("{loops:4}");
        let new_text = Text::new(&loops_text, Point::new(120, 120), style);
        new_text.draw(&mut display).unwrap();

        if loops == 100 {
            loops = -100;
        } else {
            loops += 1;
        }*/

        battery_widget.update();
        battery_widget.draw(&mut display).unwrap();

        delay.delay_millis(100);
    }
}

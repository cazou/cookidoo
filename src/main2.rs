#![no_std]
#![no_main]

mod battery;
mod battery_widget;

//mod power;

extern crate alloc;

use alloc::{format, string::ToString};
use embedded_hal_bus::spi::ExclusiveDevice;
use esp_backtrace as _;
use esp_hal::{
    analog::adc::{Adc, AdcConfig, Attenuation}, delay::Delay, gpio::{Event, Input, InputPin, Io, Level, Output, OutputPin, Pull}, handler, interrupt::{clear, InterruptConfigurable, InterruptHandler, Priority}, peripheral::Peripheral, spi::master::{Config, Spi}, time::{now, RateExtU32}, timer::timg::TimerGroup
};

use embedded_graphics::{
    mono_font::{ascii::FONT_10X20, MonoTextStyle},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, StyledDrawable},
    text::Text,
};

use esp_println::println;
use fugit::{Duration, Instant};
use loadcell::{hx711, LoadCell};

use mipidsi::{
    interface::SpiInterface,
    models::ILI9341Rgb565,
    options::{Orientation, Rotation},
    Builder,
};

use core::{cell::RefCell, mem::MaybeUninit};

use eg_seven_segment::SevenSegmentStyleBuilder;

use battery::Battery;
use battery_widget::BatteryWidget;

use esp_hal::{
    rtc_cntl::{
        reset_reason,
        sleep::{Ext0WakeupSource, WakeupLevel},
        wakeup_cause, Rtc,
    },
    Cpu,
};

use critical_section::Mutex;

use esp_hal_embassy::main;
use embassy_executor::Spawner;
use embassy_time::{Duration as EDuration, Timer};

static BUTTON: Mutex<RefCell<Option<Input>>> = Mutex::new(RefCell::new(None));
static POWER_BTN_PRESSED: Mutex<RefCell<Option<Instant<u64, 1, 1000000>>>> =
    Mutex::new(RefCell::new(None));

// TODO: Everything should update on interrupts
// * power/tar button of AnyEdge irq
// * weight update on timer interrupt
// Keep an event list with priorities so that the main loop can process them faster and work in a more "per-frame" manner
#[handler(priority=Priority::Priority1)]
fn handler() {
    critical_section::with(|cs| {
        let mut button = BUTTON.borrow_ref_mut(cs);

        button.as_mut().unwrap().clear_interrupt();

        if button.as_mut().unwrap().is_high() {
            POWER_BTN_PRESSED.borrow_ref_mut(cs).replace(now());
        } else {
            POWER_BTN_PRESSED.replace(cs, None);
        }
    });
}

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

#[embassy_executor::task]
async fn one_second_task() {
  let mut count = 0;
    loop {
        esp_println::println!("Spawn Task Count: {}", count);
        count += 1;
        Timer::after(EDuration::from_millis(1_000)).await;
    }
}

// This will be the first task running.
// It needs topower
// - power up and initialize the screen
// - show the splash (couple of seconds)
// - leave
#[embassy_executor::task]
async fn splash_screen(mut screen_power_n: Output<'static>) {
    let mut count = 0;
    loop {
        esp_println::println!("Spawn Task Count: {}", count);
        count += 1;
        if count == 5 {
            screen_power_n.set_low();
        }
        Timer::after(EDuration::from_millis(1_000)).await;
    }
}

//#[main]
async fn maini_test(spawner: Spawner) -> ! {
    if false {
        main_old();
    }

    let peripherals = esp_hal::init(esp_hal::Config::default());
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    
    esp_hal_embassy::init(timg0.timer0);

    let screen_power_n = Output::new(peripherals.GPIO15, Level::High);
    spawner.spawn(splash_screen(screen_power_n)).unwrap();

    let mut count = 0;
    loop {
        esp_println::println!("Main Task Count: {}", count);
        count += 1;
        Timer::after(EDuration::from_millis(5_000)).await;
    }
}

fn main_old() -> ! {
    init_heap();

    println!("Welcome to Cookidoo v0.1.0");
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // Define the delay struct, needed for the display driver
    let mut delay = Delay::new();

    // Define the Data/Command select pin as a digital output
    let dc = Output::new(peripherals.GPIO22, Level::Low);
    // Define the reset pin as digital outputs and make it high
    let mut rst = Output::new(peripherals.GPIO23, Level::Low);
    rst.set_high();

    // Define the SPI pins and create the SPI interface
    let sck = peripherals.GPIO18;
    let mosi = peripherals.GPIO19;
    let cs = peripherals.GPIO21;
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

    let mut screen_power_n = Output::new(peripherals.GPIO15, Level::Low);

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
    let dt = Input::new(peripherals.GPIO35, Pull::Up);
    let mut load_sensor = hx711::HX711::new(sck, dt, delay);

    // zero the readings
    load_sensor.tare(16);

    // 178/42350 -> Approximative
    load_sensor.set_scale(178f32/42350f32);

    let mut weight_text;

    /* Battery management */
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

    let charging_pin = Input::new(peripherals.GPIO25, Pull::Down);

    /* Power management */
    /* TODO: Later, power module will also be used to switch off power to the devices before sleep */

    let reason = reset_reason(Cpu::ProCpu);
    let wake_reason = wakeup_cause();

    println!("{:?} {:?}", reason, wake_reason);

    // TODO: Use GPIO 14 for:
    //  - power on (Wakeup from deepsleep)
    //  - power off (Long press)
    //  - tare (short press)

    // Define a new style.
    let style = SevenSegmentStyleBuilder::new()
        .digit_size(Size::new(45, 90)) // digits are 10x20 pixels
        .digit_spacing(5) // 5px spacing between digits
        .segment_width(8) // 5px wide segments
        .segment_color(Rgb565::GREEN) // active segments are green
        .inactive_segment_color(Rgb565::BLACK)
        .build();

    let mut need_to_sleep = false;
    //let mut button_pressed_start = None;
    let button = peripherals.GPIO4;
    let mut power_btn = Input::new(button, Pull::Down);

    let mut io = Io::new(peripherals.IO_MUX);
    // Set the interrupt handler for GPIO interrupts.
    io.set_interrupt_handler(handler);
    critical_section::with(|cs| {
        power_btn.listen(Event::AnyEdge);
        BUTTON.borrow_ref_mut(cs).replace(power_btn);
    });

    let mut last_update = None;
    let mut pressed = false;

    loop {
        println!("loop");
        let pressed_at = critical_section::with(|cs| *POWER_BTN_PRESSED.borrow_ref(cs));

        if let Some(time) = pressed_at {
            let now = now();
            let elapsed = now - time;
            //println!("time:{time}, elapsed: {elapsed} ({} -> {}), now: {now}", elapsed.to_millis(), (320 * (2000 - elapsed.to_millis() as u32))/2000);
            //TODO: Add a Progressbar widget that only repaints what is needed
            Rectangle::new(
                Point::new(0, 230),
                Size::new((320 * (elapsed.to_millis() as u32)) / 2000, 10),
            )
            .draw_styled(&PrimitiveStyle::with_fill(Rgb565::BLUE), &mut display)
            .unwrap();
            if elapsed.to_millis() > 2000 {
                need_to_sleep = true;
            }
            pressed = true;
            
        } else if pressed {
            Rectangle::new(Point::new(0, 230), Size::new(320, 10))
                .draw_styled(&PrimitiveStyle::with_fill(Rgb565::BLACK), &mut display)
                .unwrap();
            if !need_to_sleep {
                println!("Doing tare");
                load_sensor.tare(16);
                load_sensor.set_scale(178f32/42350f32);
            }
            pressed = false;
        }

        //Check if power button is pressed:
        // - more than 1 second -> Powerdown and sleep
        // - less than 1 second -> tare
        /*{
            // TODO: Check if it would be easier with an interrupt --> Would definitely be better with an interrupt
            if power_btn.is_high() && button_pressed_start.is_none() {
                button_pressed_start = Some(now());
            } else if power_btn.is_high() && button_pressed_start.is_some() {
                need_to_sleep = (now() - button_pressed_start.unwrap()).to_millis() > 1000;
            } else if power_btn.is_low() && button_pressed_start.is_some() {
                button_pressed_start = None;
                println!("Doing tare");
                load_sensor.tare(16);
                load_sensor.set_scale(1.0);
            }
        }
        */

        if need_to_sleep {
            let mut rtc = Rtc::new(peripherals.LPWR);
            let mut wake_btn = critical_section::with(|cs| BUTTON.replace(cs, None).unwrap());
            let ext0 = Ext0WakeupSource::new(&mut wake_btn, WakeupLevel::High);
            println!("Going to sleep...");
            // This is a power off, so we need to save the state (for later when in recipe) and power off all devices: TODO

            rtc.sleep_deep(&[&ext0]);
        }

        let weight = if load_sensor.is_ready() {
            if let Ok(x) = load_sensor.read_scaled() {
                println!("{x}");
                let val = x as i32;
                if val < -9999 || val > 9999 {
                    None
                } else {
                    Some(val)
                }
            } else {
                None
            }
        } else {
            None
        };

        // Use the style to draw text to a embedded-graphics `DrawTarget`.
        weight_text = match weight {
            Some(w) => format!("{w:5}"),
            None => "-----".to_string(),
        };

        // left_pos = (320/2) - 5*(45+5)/2 = 45
        // bot_pos = (240/2) + 90/2 = 165

        let new_text = Text::new(&weight_text, Point::new(35, 165), style);
        new_text.draw(&mut display).unwrap();
        Text::new(
            "g",
            new_text.bounding_box().bottom_right().unwrap() + Point::new(5, 10),
            MonoTextStyle::new(&FONT_10X20, Rgb565::GREEN),
        )
        .draw(&mut display)
        .unwrap();

        let new_update = if charging_pin.is_high() {
            //println!("charging");
            battery_widget.update().max(last_update.unwrap_or(0))
        } else {
            //println!("discharging");
            battery_widget.update().min(last_update.unwrap_or(100))
        };

        last_update = Some(new_update);
        /*println!(
            "[{}] BAT0: {:3} %",
            if charging_pin.is_high() { "+" } else { "-" },
            new_update
        );*/
        battery_widget.draw(&mut display).unwrap();

        /*if charging_pin.is_low() {
            if new_update < 2 {
                println!("Battery is under 2%, Going to deep sleep");
                let mut rtc = Rtc::new(peripherals.LPWR);

                let mut wake_btn = critical_section::with(|cs| BUTTON.replace(cs, None).unwrap());

                let ext0 = Ext0WakeupSource::new(&mut wake_btn, WakeupLevel::High);
                // This is a power off, so we need to save the state (for later when in recipe) and power off all devices: TODO
                screen_power_n.set_high();
                rtc.sleep_deep(&[&ext0]);
            } else if new_update < 5 {
                println!("Battery is under 5%, switching off screen");
                screen_power_n.set_high();
            } else {
                screen_power_n.set_low();
            }
        }
        else*/ {
            screen_power_n.set_low();
        }

        delay.delay_millis(500);
    }
}

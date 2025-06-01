use crate::hid::{ButtonId, Interactable, HID};

use embassy_time::{Duration, WithTimeout};
use esp_hal::{
    //    analog::adc::{Adc, AdcConfig, Attenuation},
    //    delay::Delay,
    gpio::{Event, Input, InputPin, Io, Level, Output, OutputPin, Pull},
    handler,
    interrupt::{clear, InterruptConfigurable, InterruptHandler, Priority},
    peripheral::Peripheral,
    //    spi::master::{Config, Spi},
    //    time::{now, RateExtU32},
    //    timer::timg::TimerGroup
};

use core::{cell::RefCell, mem::MaybeUninit};
use critical_section::Mutex;
use embassy_executor::Spawner;
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    channel::{Channel, Receiver, Sender},
};
use esp_println::println;

extern crate alloc;

use alloc::rc::Rc;
use alloc::sync::Arc;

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

static CHANNEL: Channel<CriticalSectionRawMutex, CookidooEvent, 16> = Channel::new();

enum CookidooEvent {
    //  ButtonPressed(u8),
    //  ButtonReleased(u8),
    WeightUpdated(usize),
}

pub struct Cookidoo {
    spawner: Spawner,
    pm: Arc<PowerManager>,
    //    screen: Screen,
}

impl Cookidoo {
    pub async fn new(spawner: Spawner) -> Cookidoo {
        init_heap();

        let peripherals = esp_hal::init(esp_hal::Config::default());
        let mut io = Io::new(peripherals.IO_MUX);
        let button = peripherals.GPIO4;
        let power_btn = Input::new(button, Pull::Down);

        HID::map_button(ButtonId::Center, power_btn).await.unwrap();

        let pm = Arc::new(PowerManager { test: 0 });
        HID::add_interaction(ButtonId::Center, pm.clone()).await;

        HID::start(&spawner, &mut io).await;

        Cookidoo { spawner, pm }
    }

    pub async fn run(&mut self) -> ! {
        // Start all tasks
        loop {
            match CHANNEL.receive().await {
                //CookidooEvent::ButtonPressed(id) => self.hid.pressed(id),
                //CookidooEvent::ButtonReleased(id) => self.hid.released(id),
                CookidooEvent::WeightUpdated(weight) => self.update_weight(weight),
            }
        }
    }

    fn update_weight(&mut self, weight: usize) {
        // Update widget
    }
}

struct PowerManager {
    test: usize,
}

impl Interactable for PowerManager {
    fn pressed(&self, id: ButtonId) {
        println!("Start powering down timeout...");
    }
    fn released(&self, id: ButtonId) {
        println!("Stop powering down timer...")
    }
}

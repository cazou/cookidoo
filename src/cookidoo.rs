extern crate alloc;

use crate::hid::{ButtonId, Interactable, HID};
use crate::scale::Scale;
use crate::screen::Screen;

use embassy_sync::signal::Signal;
use esp_hal::{
    gpio::{Event, Input, InputPin, Io, Level, Output, OutputPin, Pull},
    interrupt::{clear, InterruptConfigurable, InterruptHandler, Priority},
};

use core::{cell::RefCell, mem::MaybeUninit};
use embassy_executor::Spawner;
use embassy_sync::{
    blocking_mutex::raw::CriticalSectionRawMutex,
    channel::{Channel, Receiver, Sender},
};
use esp_println::println;
use esp_hal::timer::timg::TimerGroup;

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

static CHANNEL: Signal<CriticalSectionRawMutex, CookidooEvent> = Signal::new();

#[derive(Debug)]
pub enum CookidooEvent {
    WeightUpdated(isize),
}

pub struct Cookidoo {
    spawner: Spawner,
    screen: Screen,
    _pm: Arc<PowerManager>,
}

impl Cookidoo {
    pub async fn new(spawner: Spawner) -> Cookidoo {
        init_heap();

        let peripherals = esp_hal::init(esp_hal::Config::default());

        let timg0 = TimerGroup::new(peripherals.TIMG0);
        esp_hal_embassy::init(timg0.timer0);

        let mut io = Io::new(peripherals.IO_MUX);
        let button = peripherals.GPIO4;
        let power_btn = Input::new(button, Pull::Down);

        HID::map_button(ButtonId::Center, power_btn).await.unwrap();

        let pm = Arc::new(PowerManager { test: 0 });
        HID::add_interaction(ButtonId::Center, pm.clone()).await;

        //HID::start(&spawner, &mut io).await;
        
        let sck = Output::new(peripherals.GPIO32, Level::Low);
        let dt = Input::new(peripherals.GPIO35, Pull::Up);
        Scale::init(sck, dt, &CHANNEL).await;
        Scale::start(&spawner).await;

        let screen = Screen::new(
            Output::new(peripherals.GPIO22, Level::Low),
            Output::new(peripherals.GPIO23, Level::Low),
            Output::new(peripherals.GPIO21, Level::Low),
            Output::new(peripherals.GPIO18, Level::Low),
            Output::new(peripherals.GPIO19, Level::Low),
            peripherals.SPI2);

        Cookidoo { spawner, _pm: pm, screen }
    }

    pub async fn run(&mut self) -> ! {
        // Start all tasks
        loop {
            match CHANNEL.wait().await {
                // TODO: This should send the event to all listeners for that event
                CookidooEvent::WeightUpdated(weight) => self.update_weight(weight),
            }
        }
    }

    fn update_weight(&mut self, weight: isize) {
        // Update widget
        //println!("Current weight: {weight}");
        self.screen.show_weight(weight);
    }
}

struct PowerManager {
    test: usize,
}

impl Interactable for PowerManager {
    fn pressed(&self, _id: ButtonId) {
        println!("Start powering down timeout...");
    }
    fn released(&self, _id: ButtonId) {
        println!("Stop powering down timer...")
    }
}

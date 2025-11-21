extern crate alloc;

use crate::hid::{ButtonId, Interactable, HID};
use crate::scale::Scale;
use crate::screen::Screen;

use esp_hal::gpio::{Input, Io, Level, Output, Pull};

use core::mem::MaybeUninit;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel, mutex::Mutex};
use esp_hal::timer::timg::TimerGroup;
use esp_println::println;

use alloc::boxed::Box;
use alloc::collections::BTreeMap;
use alloc::sync::Arc;
use alloc::vec;
use alloc::vec::Vec;

use strum::EnumDiscriminants;

use async_trait::async_trait;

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

static COOKIDOO_INT: Mutex<CriticalSectionRawMutex, Option<CookidooInternal>> = Mutex::new(None);
static EVENT_CHANNEL: Channel<CriticalSectionRawMutex, CookidooEvent, 16> = Channel::new();

#[async_trait]
pub trait EventListener {
    async fn event_fired(&mut self, event: CookidooEvent); // -> impl Future<Output = ()>;
}

#[derive(Debug, Ord, Eq, PartialEq, PartialOrd, Clone, Copy, EnumDiscriminants)]
#[strum_discriminants(derive(Ord, PartialOrd))]
#[strum_discriminants(name(CookidooEventType))]
pub enum CookidooEvent {
    WeightUpdated(isize),
}

pub struct Cookidoo;

struct CookidooInternal {
    screen: Arc<Mutex<CriticalSectionRawMutex, Screen>>,
    listeners: BTreeMap<
        CookidooEventType,
        Vec<Arc<Mutex<CriticalSectionRawMutex, dyn EventListener + Send + Sync>>>,
    >,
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
        let button = peripherals.GPIO2;
        let second_btn = Input::new(button, Pull::Down);
        let button = peripherals.GPIO5;
        let third_btn = Input::new(button, Pull::Down);

        HID::map_button(ButtonId::Center, power_btn).await.unwrap();
        HID::map_button(ButtonId::TopLeft, second_btn)
            .await
            .unwrap();
        HID::map_button(ButtonId::BottomRight, third_btn)
            .await
            .unwrap();

        let pm = Arc::new(PowerManager { _test: 0 });
        HID::add_interaction(ButtonId::Center, pm.clone()).await;
        HID::add_interaction(ButtonId::TopLeft, pm.clone()).await;

        let sck = Output::new(peripherals.GPIO32, Level::Low);
        let dt = Input::new(peripherals.GPIO35, Pull::Up);
        let scale = Arc::new(Scale::init(sck, dt).await);
        scale.start(&spawner).await;
        HID::add_interaction(ButtonId::BottomRight, scale.clone()).await;

        HID::start(&spawner, &mut io).await;

        let screen = Arc::new(Mutex::new(Screen::new(
            Output::new(peripherals.GPIO22, Level::Low),
            Output::new(peripherals.GPIO23, Level::Low),
            Output::new(peripherals.GPIO21, Level::Low),
            Output::new(peripherals.GPIO18, Level::Low),
            Output::new(peripherals.GPIO19, Level::Low),
            peripherals.SPI2,
        )));

        COOKIDOO_INT.lock().await.replace(CookidooInternal {
            _pm: pm,
            screen,
            listeners: BTreeMap::new(),
        });

        Cookidoo {}
    }

    pub async fn signal(event: CookidooEvent) {
        EVENT_CHANNEL.send(event).await;
    }

    pub async fn run(&self) -> ! {
        // Start all tasks
        let screen = if let Some(cookidoo) = COOKIDOO_INT.lock().await.as_mut() {
            Some(cookidoo.screen.clone())
        } else {
            None
        };

        if let Some(s) = screen {
            self.connect(CookidooEventType::WeightUpdated, s).await;
        }

        loop {
            let event = EVENT_CHANNEL.receive().await;

            if let Some(cookidoo) = COOKIDOO_INT.lock().await.as_mut() {
                let listeners = if let Some(l) = cookidoo.listeners.get(&event.clone().into()) {
                    l
                } else {
                    continue;
                };

                for l in listeners {
                    l.lock().await.event_fired(event).await;
                }
            }
        }
    }

    pub async fn connect(
        &self,
        event: CookidooEventType,
        listener: Arc<Mutex<CriticalSectionRawMutex, dyn EventListener + Send + Sync + 'static>>,
    ) {
        if let Some(cookidoo) = COOKIDOO_INT.lock().await.as_mut() {
            let listeners = cookidoo.listeners.entry(event).or_insert(vec![]);
            listeners.push(listener);
        }
    }
}

struct PowerManager {
    _test: usize,
}

impl Interactable for PowerManager {
    fn pressed(&self, _id: ButtonId) {
        println!("Start powering down timeout...");
    }
    fn released(&self, _id: ButtonId) {
        println!("Stop powering down timer...")
    }
}

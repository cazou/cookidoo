extern crate alloc;

use crate::app::simple_scale::SimpleScale;
use crate::hid::{ButtonId, HID};
use crate::scale::Scale;
use crate::screen::Screen;

use embedded_graphics::primitives::{PrimitiveStyle, StyledDrawable};
use embedded_graphics::Drawable;
use esp_hal::gpio::{Input, Io, Level, Output, Pull};

use core::mem::MaybeUninit;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel, mutex::Mutex};
use esp_hal::timer::timg::TimerGroup;

use anyhow::Result;
use embedded_graphics::{
    pixelcolor::{Rgb565, RgbColor},
    prelude::{Point, Size},
    text::Text,
};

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
    ButtonPressed(ButtonId),
    ButtonReleased(ButtonId),
    ButtonLongPressed(ButtonId),
}

pub struct Cookidoo;

struct CookidooInternal {
    screen: Arc<Mutex<CriticalSectionRawMutex, Screen>>,
    scale: Arc<Mutex<CriticalSectionRawMutex, Scale>>,
    scale_app: Arc<Mutex<CriticalSectionRawMutex, SimpleScale>>,
    listeners: BTreeMap<
        CookidooEventType,
        Vec<Arc<Mutex<CriticalSectionRawMutex, dyn EventListener + Send + Sync>>>,
    >,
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

        let sck = Output::new(peripherals.GPIO32, Level::Low);
        let dt = Input::new(peripherals.GPIO35, Pull::Up);
        let scale = Arc::new(Mutex::new(Scale::init(sck, dt).await));
        scale.lock().await.start(&spawner).await;

        HID::start(&spawner, &mut io).await;

        let screen = Arc::new(Mutex::new(Screen::new(
            Output::new(peripherals.GPIO22, Level::Low),
            Output::new(peripherals.GPIO23, Level::Low),
            Output::new(peripherals.GPIO21, Level::Low),
            Output::new(peripherals.GPIO18, Level::Low),
            Output::new(peripherals.GPIO19, Level::Low),
            peripherals.SPI2,
        )));

        let scale_app = Arc::new(Mutex::new(SimpleScale::new(&spawner)));

        COOKIDOO_INT.lock().await.replace(CookidooInternal {
            screen,
            scale,
            listeners: BTreeMap::new(),
            scale_app,
        });

        Cookidoo {}
    }

    pub async fn signal(event: CookidooEvent) {
        EVENT_CHANNEL.send(event).await;
    }

    pub async fn run(&self) -> ! {
        // Start all tasks
        let (scale_app, scale) = if let Some(cookidoo) = COOKIDOO_INT.lock().await.as_mut() {
            (
                Some(cookidoo.scale_app.clone()),
                Some(cookidoo.scale.clone()),
            )
        } else {
            (None, None)
        };

        if let Some(s) = scale_app {
            self.connect(CookidooEventType::WeightUpdated, s.clone())
                .await;
            self.connect(CookidooEventType::ButtonPressed, s.clone())
                .await;
            self.connect(CookidooEventType::ButtonReleased, s).await;
        }

        if let Some(s) = scale {
            self.connect(CookidooEventType::ButtonPressed, s.clone())
                .await;
            self.connect(CookidooEventType::ButtonLongPressed, s.clone())
                .await;
            self.connect(CookidooEventType::ButtonReleased, s).await;
        }

        loop {
            let event = EVENT_CHANNEL.receive().await;
            let mut found_listeners = vec![];

            if let Some(cookidoo) = COOKIDOO_INT.lock().await.as_mut() {
                let listeners = if let Some(l) = cookidoo.listeners.get(&event.clone().into()) {
                    l
                } else {
                    continue;
                };

                found_listeners = listeners.iter().map(|l| l.clone()).collect();
            }

            for l in &found_listeners {
                l.lock().await.event_fired(event).await;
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

    pub async fn draw<T: Drawable<Color = Rgb565, Output = Point>>(widget: T) -> Result<()> {
        let mut cookidoo = COOKIDOO_INT.lock().await;
        let mut screen = cookidoo.as_mut().unwrap().screen.lock().await;
        widget.draw(&mut *screen).unwrap();

        Ok(())
    }

    pub async fn draw_styled<
        T: StyledDrawable<PrimitiveStyle<Rgb565>, Color = Rgb565, Output = ()>,
    >(
        widget: T,
        style: &PrimitiveStyle<Rgb565>,
    ) -> Result<()> {
        let mut cookidoo = COOKIDOO_INT.lock().await;
        let mut screen = cookidoo.as_mut().unwrap().screen.lock().await;
        widget.draw_styled(style, &mut *screen).unwrap();

        Ok(())
    }
}

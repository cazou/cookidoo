use crate::cookidoo::{Cookidoo, CookidooEvent, EventListener};
use async_trait::async_trait;
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, mutex::Mutex, signal::Signal};
use embassy_time::{Duration, Timer};
use esp_hal::{
    delay::Delay,
    gpio::{Input, Output},
};
use loadcell::{hx711, LoadCell};

use alloc::boxed::Box;

static SCALE_INSTANCE: Mutex<CriticalSectionRawMutex, Option<ScaleParams>> = Mutex::new(None);
static TARE_SIGNAL: Signal<CriticalSectionRawMutex, bool> = Signal::new();

struct ScaleParams {
    sensor: hx711::HX711<Output<'static>, Input<'static>, Delay>,
    running: bool,
    last_weight: Option<isize>,
    cancel_tare: bool,
}

pub struct Scale;

impl Scale {
    pub async fn init(mut sck: Output<'static>, dt: Input<'static>) -> Scale {
        /*
         * Initialize load sensor.
         */
        sck.set_low();
        let delay = Delay::new();
        let mut sensor = hx711::HX711::new(sck, dt, delay);

        // zero the readings
        sensor.tare(16);

        // 178/42350 -> Approximative
        sensor.set_scale(178f32 / 42350f32); // Could be configured

        SCALE_INSTANCE.lock().await.replace(ScaleParams {
            sensor,
            last_weight: None,
            running: false,
            cancel_tare: false,
        });

        Scale
    }

    // TODO: Return a status
    pub async fn start(&self, spawner: &Spawner) {
        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            scale.running = true;
            if spawner.spawn(poll_weight_updates()).is_err() {
                scale.running = false;
                return;
            }
            if spawner.spawn(tare_task()).is_err() {
                scale.running = false;
                return;
            }
        }
    }

    /*
        pub async fn stop(&self) {
            if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
                scale.running = false;
            }
        }
    */
    pub async fn start_tare(&self) {
        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            scale.cancel_tare = false;
            TARE_SIGNAL.signal(true);
        }
    }

    pub async fn cancel_tare(&self) {
        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            scale.cancel_tare = true;
        }
    }
}

#[async_trait]
impl EventListener for Scale {
    async fn event_fired(&mut self, event: CookidooEvent) {
        match event {
            CookidooEvent::ButtonPressed(_) => self.start_tare().await,
            CookidooEvent::ButtonReleased(_) => self.cancel_tare().await,
            _ => ()
        };
    }
}

async fn is_running() -> bool {
    match SCALE_INSTANCE.lock().await.as_ref() {
        None => false,
        Some(scale) => scale.running,
    }
}

#[embassy_executor::task]
async fn poll_weight_updates() {
    while is_running().await {
        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            if let Ok(val) = scale.sensor.read_scaled() {
                let weight = val as isize;
                if scale.last_weight.is_none() || scale.last_weight.unwrap() != weight {
                    Cookidoo::signal(CookidooEvent::WeightUpdated(weight)).await;
                }

                scale.last_weight.replace(weight);
            }
        }

        Timer::after(Duration::from_millis(100)).await;
    }
}

#[embassy_executor::task]
async fn tare_task() {
    while is_running().await {
        TARE_SIGNAL.wait().await;

        Timer::after(Duration::from_millis(500)).await; // simulate long press FIXME: This should
                                                        // be done by HID

        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            if !scale.cancel_tare {
                scale.sensor.tare(16);
            }
        }
    }
}

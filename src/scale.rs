use loadcell::{hx711, LoadCell};
use esp_hal::{delay::Delay, gpio::{Input, Output}};
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel, mutex::Mutex, signal::Signal};
use crate::cookidoo::CookidooEvent;
use embassy_time::{Duration, Timer};

use esp_println::println;

static SCALE_INSTANCE: Mutex<CriticalSectionRawMutex, Option<Scale>> = Mutex::new(None);

pub struct Scale {
    sensor: hx711::HX711<Output<'static>, Input<'static>, Delay>,
    running: bool,
    last_weight: Option<isize>,
    channel: &'static Signal<CriticalSectionRawMutex, CookidooEvent>,
    // TODO: Revisit inners later so that a nice Scale object can be returned
}

impl Scale {
    //pub async fn map_button(id: ButtonId, hw: Input<'static>) -> Result<(), usize> {
    pub async fn init(mut sck: Output<'static>, dt: Input<'static>, channel: &'static Signal<CriticalSectionRawMutex, CookidooEvent>) {
        /*
         * Initialize load sensor.
         */
        //let sck = Output::new(peripherals.GPIO32, Level::Low);
        //let dt = Input::new(peripherals.GPIO35, Pull::Up);
        sck.set_low();
        let delay = Delay::new();
        let mut sensor = hx711::HX711::new(sck, dt, delay);

        // zero the readings
        sensor.tare(16);

        // 178/42350 -> Approximative
        sensor.set_scale(178f32/42350f32); // Could be configured

        SCALE_INSTANCE.lock().await.replace(Scale {
            sensor,
            last_weight: None,
            channel,
            running: false,
        });
    }

    pub async fn start(spawner: &Spawner) {
        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            scale.running = true;
            if spawner.spawn(poll_weight_updates()).is_err() {
                scale.running = false;
            }
        }
    }

    pub async fn stop() {
        if let Some(scale) = SCALE_INSTANCE.lock().await.as_mut() {
            scale.running = false;
        }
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
                    scale.channel.signal(CookidooEvent::WeightUpdated(weight));
                }

                scale.last_weight.replace(weight);
            }
        }

        Timer::after(Duration::from_millis(100)).await;
    }
}

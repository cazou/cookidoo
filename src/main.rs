/*
#![no_std]
#![no_main]

use esp_backtrace as _;
use embassy_executor::Spawner;
use esp_hal_embassy::main;
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use esp_println::println;
use embassy_time::{Duration, Timer};
use esp_hal::timer::timg::TimerGroup;


use embassy_sync::signal::Signal;
static SHARED: Signal<CriticalSectionRawMutex, u32> = Signal::new();

#[embassy_executor::task]
async fn async_task() {
    let mut idx = 1;
    loop {
        println!("signal");
        SHARED.signal(idx);
        idx = idx.wrapping_mul(2);
        if idx == 0 {
            idx = 1;
        }
        Timer::after(Duration::from_millis(100)).await;
    }
}

#[main]
async fn main(spawner: Spawner) -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    println!("start");

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_hal_embassy::init(timg0.timer0);

    // Spawn async blinking task
    spawner.spawn(async_task()).unwrap();

    loop {
        let val = SHARED.wait().await;
        println!("Signal Detected {:02}", val);
    }
}
*/
#![no_std]
#![no_main]

mod cookidoo;
mod hid;
mod scale;
mod screen;

use esp_backtrace as _;

use cookidoo::Cookidoo;
use embassy_executor::Spawner;
use esp_hal_embassy::main;

#[main]
async fn main(spawner: Spawner) -> ! {
    let mut cookidoo = Cookidoo::new(spawner).await;
    cookidoo.run().await
}

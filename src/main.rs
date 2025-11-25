#![no_std]
#![no_main]

extern crate alloc;

mod app;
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
    let cookidoo = Cookidoo::new(spawner).await;
    cookidoo.run().await
}

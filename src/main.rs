#![no_std]
#![no_main]

mod cookidoo;
mod hid;

use esp_backtrace as _;

use cookidoo::Cookidoo;
use embassy_executor::Spawner;
use esp_hal_embassy::main;

#[main]
async fn main(spawner: Spawner) -> ! {
    let mut cookidoo = Cookidoo::new(spawner).await;
    cookidoo.run().await
}

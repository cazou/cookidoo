/*use esp_hal::{gpio::{GpioPin, RtcPin}, peripheral::{self, Peripheral}, peripherals, rtc_cntl::{reset_reason, sleep::{Ext0WakeupSource, WakeupLevel}, wakeup_cause, Rtc}, Cpu};
use esp_println::println;

struct Power<const GPIONUM: u8>;

impl<'a, const GPIONUM: u8> Power<GPIONUM> {
    pub fn sleep(gpio: impl RtcPin + Peripheral<P = peripherals::RTC_IO>/*GpioPin<GPIONUM>*/, lpwr: impl Peripheral<P = peripherals::LPWR> + 'a) {
        //peripherals::RTC_IO

    }
}*/
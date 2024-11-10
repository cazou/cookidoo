use esp_hal::{
    analog::adc::{Adc, AdcChannel, AdcPin, RegisterAccess}, gpio::GpioPin
};
use esp_println::println;

pub struct Battery<'a, ADC, const GPIONUM: u8> {
    adc: Adc<'a, ADC>,
    pin: AdcPin<GpioPin<GPIONUM>, ADC>,
    low_level: u8,
    critical_level: u8,
}

#[derive(PartialEq, Eq)]
pub enum BatteryState {
    Normal,
    Low,
    Critical,
    Charging,
    Unknown,
}

impl<'a, ADC, const GPIONUM: u8> Battery<'a, ADC, GPIONUM>
where
    ADC: RegisterAccess,
    GpioPin<GPIONUM>: AdcChannel
{
    pub fn new(adc: Adc<'a, ADC>, pin: AdcPin<GpioPin<GPIONUM>, ADC>) -> Battery<'a, ADC, GPIONUM> {
        Battery {
            adc,
            pin,
            low_level: 20,
            critical_level: 10,
        }
    }

    pub fn current_level(&mut self) -> u8 {
        (self.current_level_raw()/41) as u8
    }

    pub fn current_level_raw(&mut self) -> usize {
        let mut raw = [0u16; 16];
        for i in 0..raw.len() {
            raw[i] = nb::block!(self.adc.read_oneshot(&mut self.pin)).unwrap();
        }

        raw.iter().fold(0, |v, a| v + *a) as usize / raw.len()
    }

    pub fn is_charging(&self) -> bool {
        false
    }

    pub fn state(&mut self) -> BatteryState {
        let current_level = self.current_level();
        if self.is_charging() {
            BatteryState::Charging
        } else if current_level <= self.critical_level {
            BatteryState::Critical
        } else if current_level <= self.low_level {
            BatteryState::Low
        } else {
            BatteryState::Normal
        }
    }
}